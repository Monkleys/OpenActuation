//! The main loop.

use crate::platform::{self, Platform};
use openactuation_core::device::{Depths, Device, DeviceInfo, DeviceSource};
use openactuation_core::engine::{Engine, KeyEvent};
use openactuation_core::error::{Error, Result};
use openactuation_core::keys::KeyId;
use openactuation_core::settings::{DEFAULT_DEVICE, DeviceSettings, Settings};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const ENGINE_THREAD: &str = "engine";

pub struct Shared {
    pub status: Mutex<String>,
    pub live: Mutex<Live>,
    pub device: Mutex<Option<DeviceInfo>>,
    pub settings: RwLock<Settings>,
    /// Where settings are saved. `None` in tests.
    pub settings_path: Option<PathBuf>,
    pub quit: AtomicBool,
    pub paused: AtomicBool,
    /// False while a keyboard is taken over.
    pub handed_back: AtomicBool,
}

#[derive(Clone, Default, Serialize)]
pub struct Live {
    pub depths: Depths,
    pub held: Vec<KeyId>,
}

// A panic on one thread shouldn't take the others down, so poisoned locks are used anyway.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
pub fn read<T>(l: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    l.read().unwrap_or_else(PoisonError::into_inner)
}
pub fn write<T>(l: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    l.write().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    pub fn new(settings: Settings, settings_path: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            status: Mutex::new("starting".into()),
            live: Mutex::new(Live::default()),
            device: Mutex::new(None),
            settings: RwLock::new(settings),
            settings_path,
            quit: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            handed_back: AtomicBool::new(true),
        })
    }

    pub fn device_id(&self) -> String {
        lock(&self.device)
            .as_ref()
            .map_or(DEFAULT_DEVICE.to_string(), |d| d.id.to_string())
    }

    pub fn device_settings(&self) -> DeviceSettings {
        read(&self.settings).device(&self.device_id())
    }

    pub fn set_status(&self, s: impl Into<String>) {
        let s = s.into();
        let mut current = lock(&self.status);
        if *current != s {
            log::info!("{s}");
            *current = s;
        }
    }
}

pub fn settings_path() -> PathBuf {
    crate::paths::config_dir().join("settings.json")
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub check_every: Duration,
    pub keep_alive_every: Duration,
    pub retry_delay: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            check_every: Duration::from_secs(1),
            keep_alive_every: Duration::from_secs(10),
            retry_delay: Duration::from_secs(2),
        }
    }
}

/// The platform is created on the engine thread (see `Platform`).
pub fn spawn_engine(
    source: Box<dyn DeviceSource>,
    platform: impl FnOnce() -> Box<dyn Platform> + Send + 'static,
    shared: Arc<Shared>,
    timing: Timing,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name(ENGINE_THREAD.into())
        .spawn(move || run(source, platform(), shared, timing))
}

/// A panic on another thread can end the process without unwinding the engine thread, so stop
/// the engine and wait for the hand-back. The engine thread itself hands back while unwinding.
pub fn install_panic_hook(shared: Arc<Shared>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        if std::thread::current().name() != Some(ENGINE_THREAD) {
            shared.quit.store(true, Ordering::SeqCst);
            let until = Instant::now() + Duration::from_secs(2);
            while !shared.handed_back.load(Ordering::SeqCst) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        previous(info);
    }));
}

struct Driver {
    source: Box<dyn DeviceSource>,
    device: Option<Box<dyn Device>>,
    platform: Box<dyn Platform>,
    engine: Engine,
    events: Vec<KeyEvent>,
    shared: Arc<Shared>,
    active: bool,
    reports: u64,
}

impl Driver {
    fn find_device(&mut self) -> Result<()> {
        if self.device.is_none() {
            let device = self.source.detect()?;
            *lock(&self.shared.device) = Some(device.info().clone());
            self.device = Some(device);
        }
        Ok(())
    }

    fn pause_reason(&self, hands_off: bool) -> Option<String> {
        let apps = self
            .device
            .as_ref()
            .map_or(&[][..], |d| d.info().vendor_apps);
        if self.shared.paused.load(Ordering::Relaxed) {
            Some("paused".into())
        } else if let Some(app) = platform::running_vendor_app(self.platform.as_ref(), apps) {
            Some(format!("{app} is running"))
        } else if let Err(why) = self.platform.input_ready() {
            Some(why)
        } else if self.platform.screen_locked() && !self.platform.types_when_locked() {
            Some("screen is locked".into())
        } else if hands_off {
            Some("keyboard was replugged on the lock screen; resumes after unlock".into())
        } else {
            None
        }
    }

    fn take_over(&mut self) -> Result<()> {
        let device = self.device.as_mut().ok_or(Error::NotFound)?;
        self.shared.handed_back.store(false, Ordering::SeqCst);
        if let Err(e) = device.take_over() {
            self.shared.handed_back.store(true, Ordering::SeqCst);
            return Err(e);
        }
        let (delay, interval) = self.platform.repeat_timing();
        self.engine.repeat_delay = delay;
        self.engine.repeat_interval = interval;
        self.active = true;
        self.reports = 0;
        Ok(())
    }

    fn hand_back(&mut self) {
        self.release_all();
        if self.active {
            log::debug!("{} depth reports this session", self.reports);
            if let Some(Err(e)) = self.device.as_mut().map(|d| d.hand_back()) {
                log::warn!("cannot hand typing back to the keyboard: {e}");
            }
        }
        self.active = false;
        self.shared.handed_back.store(true, Ordering::SeqCst);
    }

    /// The keyboard is gone; an unplugged keyboard resets itself, so there is nothing to hand back.
    fn lost(&mut self) {
        self.release_all();
        self.active = false;
        self.device = None;
        *lock(&self.shared.live) = Live::default();
        self.shared.handed_back.store(true, Ordering::SeqCst);
    }

    fn release_all(&mut self) {
        self.engine.release_all(&mut self.events);
        self.flush();
    }

    fn flush(&mut self) {
        let modifiers = read(&self.shared.settings).mac_modifiers;
        for ev in self.events.drain(..) {
            log::trace!(
                "{} {}{}",
                ev.key.name(),
                if ev.down { "down" } else { "up" },
                if ev.repeat { " (repeat)" } else { "" }
            );
            self.platform.send(ev.key, ev.down, ev.repeat, modifiers);
        }
    }

    fn pump(&mut self) -> Result<()> {
        let settings = self.shared.device_settings();
        let until = Instant::now() + Duration::from_millis(50);
        while Instant::now() < until {
            let device = self.device.as_mut().ok_or(Error::NotFound)?;
            // wait once, then drain: reports arrive faster than a timed read returns on Windows
            let mut next = device.read(2)?;
            while let Some(depths) = next {
                self.reports += 1;
                self.engine
                    .update(&depths, &settings, Instant::now(), &mut self.events);
                *lock(&self.shared.live) = Live {
                    depths,
                    held: self.engine.held().collect(),
                };
                next = self.device.as_mut().ok_or(Error::NotFound)?.read(0)?;
            }
            if let Some(ev) = self.engine.tick(Instant::now()) {
                self.events.push(ev);
            }
            self.flush();
        }
        Ok(())
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        // runs while unwinding from a panic too
        if self.active {
            self.hand_back();
        }
    }
}

pub fn run(
    source: Box<dyn DeviceSource>,
    platform: Box<dyn Platform>,
    shared: Arc<Shared>,
    timing: Timing,
) {
    let (delay, interval) = platform.repeat_timing();
    let mut d = Driver {
        source,
        device: None,
        platform,
        engine: Engine::new(delay, interval),
        events: Vec::new(),
        shared: shared.clone(),
        active: false,
        reports: 0,
    };
    let mut last_check: Option<Instant> = None;
    let mut last_keep_alive = Instant::now();
    let mut hands_off = false; // replugged on the lock screen: the keyboard types by itself until unlock

    while !shared.quit.load(Ordering::SeqCst) {
        if !d.active || last_check.is_none_or(|t| t.elapsed() >= timing.check_every) {
            last_check = Some(Instant::now());
            if let Err(e) = d.find_device() {
                shared.set_status(match e {
                    Error::NotFound => "waiting for keyboard".to_string(),
                    e => format!("waiting for keyboard: {e}"),
                });
                std::thread::sleep(timing.retry_delay);
                continue;
            }
            hands_off &= d.platform.screen_locked();
            match (d.pause_reason(hands_off), d.active) {
                (Some(why), true) => {
                    d.hand_back();
                    *lock(&shared.live) = Live::default();
                    shared.set_status(format!("paused: {why}"));
                }
                (Some(why), false) => shared.set_status(format!("paused: {why}")),
                (None, false) => match d.take_over() {
                    Ok(()) => {
                        last_keep_alive = Instant::now();
                        shared.set_status("active");
                    }
                    Err(e) => {
                        log::warn!("cannot take over the keyboard: {e}");
                        d.lost();
                        shared.set_status(format!("waiting for keyboard: {e}"));
                        std::thread::sleep(timing.retry_delay);
                        continue;
                    }
                },
                (None, true) => {}
            }
        }

        if !d.active {
            std::thread::sleep(timing.check_every.min(Duration::from_millis(300)));
            continue;
        }

        if let Err(e) = d.pump() {
            match &e {
                Error::Disconnected(_) => log::info!("keyboard disconnected"),
                e => log::warn!("keyboard error: {e}"),
            }
            hands_off = d.platform.screen_locked() && d.platform.types_when_locked();
            d.lost();
            shared.set_status("reconnecting");
            std::thread::sleep(timing.retry_delay);
            continue;
        }

        if d.engine.is_idle() && last_keep_alive.elapsed() >= timing.keep_alive_every {
            last_keep_alive = Instant::now();
            if let Some(Err(e)) = d.device.as_mut().map(|dev| dev.keep_alive()) {
                log::debug!("keep-alive failed: {e}");
            }
        }
    }

    d.hand_back();
    shared.set_status("stopped");
}
