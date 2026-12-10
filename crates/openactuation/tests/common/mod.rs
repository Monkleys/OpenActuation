//! Fakes for the main loop. Everything they see is recorded in one event log.

#![allow(dead_code)]

use openactuation::app::{self, Shared, Timing};
use openactuation::platform::Platform;
use openactuation_core::device::{Depths, Device, DeviceInfo, DeviceSource, VendorApp};
use openactuation_core::error::{Error, Result};
use openactuation_core::keys::KeyId;
use openactuation_core::layout;
use openactuation_core::settings::{MacModifiers, Settings};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const DEVICE_ID: &str = "fake";
pub const VENDOR: VendorApp = VendorApp {
    name: "Fake Vendor",
    windows: &["fakevendor"],
    macos: &["fakevendor"],
    linux: &["fakevendor"],
};

pub type Log = Arc<Mutex<Vec<String>>>;

pub enum Step {
    Report(Vec<(KeyId, u8)>),
    Disconnect,
    Panic,
}

pub type Script = Arc<Mutex<VecDeque<Step>>>;

struct FakeDevice {
    info: DeviceInfo,
    script: Script,
    log: Log,
}

impl Device for FakeDevice {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }
    fn take_over(&mut self) -> Result<()> {
        self.log.lock().unwrap().push("take_over".into());
        Ok(())
    }
    fn hand_back(&mut self) -> Result<()> {
        self.log.lock().unwrap().push("hand_back".into());
        Ok(())
    }
    fn keep_alive(&mut self) -> Result<()> {
        self.log.lock().unwrap().push("keep_alive".into());
        Ok(())
    }
    fn read(&mut self, timeout_ms: i32) -> Result<Option<Depths>> {
        let step = self.script.lock().unwrap().pop_front();
        match step {
            Some(Step::Report(keys)) => Ok(Some(keys.into_iter().collect())),
            Some(Step::Disconnect) => Err(Error::Disconnected("unplugged".into())),
            Some(Step::Panic) => panic!("scripted panic"),
            None => {
                if timeout_ms > 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(None)
            }
        }
    }
}

struct FakeSource {
    devices: VecDeque<FakeDevice>,
}

impl DeviceSource for FakeSource {
    fn detect(&mut self) -> Result<Box<dyn Device>> {
        self.devices
            .pop_front()
            .map(|d| Box::new(d) as Box<dyn Device>)
            .ok_or(Error::NotFound)
    }
    fn hand_back_all(&mut self) -> Result<usize> {
        Ok(0)
    }
}

pub struct FakePlatform {
    log: Log,
    vendor_running: Arc<AtomicBool>,
    locked: Arc<AtomicBool>,
}

impl Platform for FakePlatform {
    fn send(&mut self, key: KeyId, down: bool, repeat: bool, _: MacModifiers) {
        let what = if repeat {
            "repeat"
        } else if down {
            "down"
        } else {
            "up"
        };
        self.log
            .lock()
            .unwrap()
            .push(format!("{} {what}", key.name()));
    }
    fn repeat_timing(&self) -> (Duration, Duration) {
        (Duration::from_secs(5), Duration::from_secs(1))
    }
    fn input_ready(&self) -> std::result::Result<(), String> {
        Ok(())
    }
    fn screen_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }
    fn types_when_locked(&self) -> bool {
        false
    }
    fn processes(&self) -> Vec<String> {
        if self.vendor_running.load(Ordering::SeqCst) {
            vec!["fakevendor".into()]
        } else {
            Vec::new()
        }
    }
}

pub struct Harness {
    pub log: Log,
    pub shared: Arc<Shared>,
    pub scripts: Vec<Script>,
    pub vendor_running: Arc<AtomicBool>,
    pub locked: Arc<AtomicBool>,
    engine: Option<JoinHandle<()>>,
}

/// Keep-alive is effectively off so event logs stay exact.
pub const FAST: Timing = Timing {
    check_every: Duration::from_millis(5),
    keep_alive_every: Duration::from_secs(3600),
    retry_delay: Duration::from_millis(5),
};

impl Harness {
    /// Runs the real engine thread. Fake keyboards are handed out in order each time it looks.
    pub fn start(keyboards: usize, settings: Settings) -> Self {
        Self::start_with(keyboards, settings, FAST)
    }

    /// Like `start`, but the vendor app is already running when the engine starts.
    pub fn start_with_vendor_running(keyboards: usize, settings: Settings) -> Self {
        Self::build(keyboards, settings, FAST, true)
    }

    pub fn start_with(keyboards: usize, settings: Settings, timing: Timing) -> Self {
        Self::build(keyboards, settings, timing, false)
    }

    fn build(keyboards: usize, settings: Settings, timing: Timing, vendor_running: bool) -> Self {
        let log: Log = Arc::default();
        let scripts: Vec<Script> = (0..keyboards).map(|_| Script::default()).collect();
        let devices = scripts
            .iter()
            .map(|script| FakeDevice {
                info: DeviceInfo {
                    id: DEVICE_ID,
                    name: "Fake Keyboard",
                    vendor_id: 1,
                    product_id: 2,
                    layout: layout::ansi_full_size(),
                    full_travel_mm: 3.6,
                    vendor_apps: &[VENDOR],
                },
                script: script.clone(),
                log: log.clone(),
            })
            .collect();
        let vendor_running = Arc::new(AtomicBool::new(vendor_running));
        let locked = Arc::new(AtomicBool::new(false));
        let shared = Shared::new(settings, None);
        let platform = FakePlatform {
            log: log.clone(),
            vendor_running: vendor_running.clone(),
            locked: locked.clone(),
        };
        let engine = app::spawn_engine(
            Box::new(FakeSource { devices }),
            move || Box::new(platform),
            shared.clone(),
            timing,
        )
        .expect("spawn engine");
        Self {
            log,
            shared,
            scripts,
            vendor_running,
            locked,
            engine: Some(engine),
        }
    }

    pub fn push(&self, keyboard: usize, step: Step) {
        self.scripts[keyboard].lock().unwrap().push_back(step);
    }

    pub fn events(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn status(&self) -> String {
        app::lock(&self.shared.status).clone()
    }

    /// Fails the test after 3 s.
    pub fn wait(&self, what: &str, done: impl Fn(&[String]) -> bool) {
        let until = Instant::now() + Duration::from_secs(3);
        while !done(&self.events()) {
            assert!(
                Instant::now() < until,
                "timed out waiting for {what}; events: {:?}; status: {}",
                self.events(),
                self.status()
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn wait_for_event(&self, event: &str) {
        self.wait(event, |e| e.iter().any(|x| x == event));
    }

    /// Returns false if the engine thread panicked.
    pub fn stop(&mut self) -> bool {
        self.shared.quit.store(true, Ordering::SeqCst);
        self.engine.take().is_some_and(|h| h.join().is_ok())
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::SeqCst);
    }
}

pub fn index(events: &[String], event: &str) -> usize {
    events
        .iter()
        .position(|e| e == event)
        .unwrap_or_else(|| panic!("no {event:?} in {events:?}"))
}
