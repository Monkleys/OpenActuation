//! Tray icon and settings window, on the main thread's event loop.

use crate::app::{Shared, lock, read, write};
use crate::{autostart, control};
use openactuation_core::keys::KeyId;
use openactuation_core::settings::{DeviceSettings, MacModifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{WebContext, WebView, WebViewBuilder};

/// WebView2 serves custom schemes as `http://<scheme>.localhost`.
#[cfg(windows)]
const PAGE_URL: &str = "http://oa.localhost/";
#[cfg(not(windows))]
const PAGE_URL: &str = "oa://localhost/";

/// The page can talk to the app, so the web view never leaves the built-in pages (on Windows
/// it may run with admin rights).
fn allowed_url(url: &str) -> bool {
    url.strip_prefix(PAGE_URL)
        .is_some_and(|rest| !rest.starts_with('/') && !rest.starts_with('@'))
}

enum UserEvent {
    Menu(MenuEvent),
    Tray(TrayIconEvent),
    Ipc(String),
    Control(control::Command),
    StartupChanged {
        admin: bool,
        result: Result<(), String>,
    },
}

/// The page edits the connected keyboard's settings and the app settings as one object.
#[derive(Deserialize, Serialize)]
struct SettingsView {
    /// The keyboard these settings belong to, as the page was shown them: the keyboard may
    /// change before the page saves.
    #[serde(default)]
    device_id: Option<String>,
    actuation_mm: f64,
    release_gap_mm: f64,
    full_travel_mm: f64,
    per_key: BTreeMap<KeyId, f64>,
    mac_modifiers: MacModifiers,
    run_as_admin: bool,
}

impl SettingsView {
    fn of(shared: &Shared) -> Self {
        let id = shared.device_id();
        let d = read(&shared.settings).device(&id);
        let s = read(&shared.settings);
        Self {
            device_id: Some(id),
            actuation_mm: d.actuation_mm,
            release_gap_mm: d.release_gap_mm,
            full_travel_mm: d.full_travel_mm,
            per_key: d.per_key,
            mac_modifiers: s.mac_modifiers,
            run_as_admin: s.run_as_admin,
        }
    }

    fn apply(self, shared: &Shared) -> openactuation_core::Result<()> {
        let device = DeviceSettings {
            actuation_mm: self.actuation_mm,
            release_gap_mm: self.release_gap_mm,
            full_travel_mm: self.full_travel_mm,
            per_key: self.per_key,
        };
        device.validate()?;
        let id = self.device_id.unwrap_or_else(|| shared.device_id());
        let mut s = write(&shared.settings);
        s.set_device(&id, device);
        s.mac_modifiers = self.mac_modifiers;
        s.run_as_admin = self.run_as_admin;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Ipc {
    Init,
    Save { settings: SettingsView },
    Pause { paused: bool },
    Startup { enabled: bool, admin: bool },
}

const ICON_SIZE: u32 = 32;

/// macOS gets a black template image, which the menu bar recolours for light and dark mode.
fn tray_icon_image(active: bool) -> tray_icon::Icon {
    let rgba = if cfg!(target_os = "macos") {
        crate::assets::ICON_TEMPLATE_32
    } else if active {
        crate::assets::ICON_ACTIVE_32
    } else {
        crate::assets::ICON_PAUSED_32
    };
    tray_icon::Icon::from_rgba(rgba.to_vec(), ICON_SIZE, ICON_SIZE).expect("valid icon")
}

struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    open: MenuItem,
    pause: MenuItem,
    quit: MenuItem,
    shown: Option<(String, bool)>,
}

impl Tray {
    fn build() -> Result<Self, String> {
        let status = MenuItem::new("Starting", false, None);
        let open = MenuItem::new("Settings…", true, None);
        let pause = MenuItem::new("Pause", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &status,
            &PredefinedMenuItem::separator(),
            &open,
            &pause,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_tooltip("openactuation")
            .with_icon(tray_icon_image(false))
            .with_icon_as_template(cfg!(target_os = "macos"))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            icon,
            status,
            open,
            pause,
            quit,
            shown: None,
        })
    }

    fn refresh(&mut self, status: &str, paused: bool) {
        if self
            .shown
            .as_ref()
            .is_some_and(|(s, p)| s == status && *p == paused)
        {
            return;
        }
        let mut line = status.to_string();
        if let Some(first) = line.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        self.status.set_text(&line);
        self.pause.set_text(if paused { "Resume" } else { "Pause" });
        let _ = self
            .icon
            .set_tooltip(Some(format!("openactuation: {status}")));
        let _ = self
            .icon
            .set_icon(Some(tray_icon_image(status == "active")));
        self.shown = Some((status.to_string(), paused));
    }
}

struct SettingsWindow {
    // field order matters: the web view must be dropped before its window
    webview: WebView,
    window: Window,
    last_live: String,
}

impl SettingsWindow {
    fn open(
        target: &EventLoopWindowTarget<UserEvent>,
        context: &mut WebContext,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self, String> {
        let icon =
            tao::window::Icon::from_rgba(crate::assets::ICON_ACTIVE_64.to_vec(), 64, 64).ok();
        let window = WindowBuilder::new()
            .with_title("openactuation")
            .with_inner_size(LogicalSize::new(1320.0, 1000.0))
            .with_min_inner_size(LogicalSize::new(900.0, 640.0))
            .with_window_icon(icon)
            .build(target)
            .map_err(|e| e.to_string())?;
        let webview = WebViewBuilder::new_with_web_context(context)
            .with_custom_protocol("oa".into(), |_id, request| {
                let (body, mime, status) = match crate::assets::get(request.uri().path()) {
                    Some((bytes, mime)) => (bytes, mime, 200),
                    None => (&b"not found"[..], "text/plain", 404),
                };
                wry::http::Response::builder()
                    .status(status)
                    .header("Content-Type", mime)
                    .body(std::borrow::Cow::Borrowed(body))
                    .expect("valid response")
            })
            .with_url(PAGE_URL)
            .with_navigation_handler(|url| {
                let ok = allowed_url(&url);
                if !ok {
                    log::warn!("blocked the settings window from opening {url}");
                }
                ok
            })
            .with_new_window_req_handler(|url, _| {
                log::warn!("blocked the settings window from opening {url}");
                wry::NewWindowResponse::Deny
            })
            .with_devtools(cfg!(debug_assertions))
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(UserEvent::Ipc(req.body().clone()));
            });
        #[cfg(not(target_os = "linux"))]
        let webview = webview.build(&window);
        // `build` needs X11; GTK's container works on Wayland too
        #[cfg(target_os = "linux")]
        let webview = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            match window.default_vbox() {
                Some(vbox) => webview.build_gtk(vbox),
                None => webview.build(&window),
            }
        };
        let webview = webview.map_err(|e| format!("cannot create the web view: {e}"))?;
        Ok(Self {
            webview,
            window,
            last_live: String::new(),
        })
    }

    fn call(&self, function: &str, json: &str) {
        let _ = self
            .webview
            .evaluate_script(&format!("window.oa && window.oa.{function}({json})"));
    }

    fn focus(&self) {
        self.window.set_minimized(false);
        self.window.set_visible(true);
        self.window.set_focus();
    }
}

struct Gui {
    shared: Arc<Shared>,
    proxy: EventLoopProxy<UserEvent>,
    tray: Option<Tray>,
    window: Option<SettingsWindow>,
    context: WebContext,
    startup: autostart::Status,
    startup_busy: bool,
}

impl Gui {
    fn show_window(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        if let Some(w) = &self.window {
            w.focus();
            return;
        }
        match SettingsWindow::open(target, &mut self.context, self.proxy.clone()) {
            Ok(w) => {
                w.focus();
                self.window = Some(w);
            }
            Err(e) => log::error!("cannot open the settings window: {e}"),
        }
    }

    fn state_json(&self) -> String {
        serde_json::json!({
            "status": *lock(&self.shared.status),
            "settings": SettingsView::of(&self.shared),
            "paused": self.shared.paused.load(Ordering::Relaxed),
            "platform": std::env::consts::OS,
            "version": env!("CARGO_PKG_VERSION"),
            "startup": self.startup,
            "startupBusy": self.startup_busy,
            "device": *lock(&self.shared.device),
            "keys": self.key_info(),
        })
        .to_string()
    }

    fn key_info(&self) -> serde_json::Value {
        let device = lock(&self.shared.device);
        let keys = device
            .iter()
            .flat_map(|d| d.layout.keys.iter())
            .filter_map(|k| k.id.info());
        serde_json::Value::Object(
            keys.map(|k| {
                (
                    k.id.0.to_string(),
                    serde_json::to_value(k).unwrap_or_default(),
                )
            })
            .collect(),
        )
    }

    fn save_settings(&self) {
        let Some(path) = &self.shared.settings_path else {
            return;
        };
        if let Err(e) = read(&self.shared.settings).save(path) {
            log::error!("cannot save settings to {}: {e}", path.display());
            self.push_error(&format!("cannot save settings: {e}"));
        }
    }

    fn push_state(&self) {
        if let Some(w) = &self.window {
            w.call("state", &self.state_json());
        }
    }

    fn push_error(&self, message: &str) {
        if let Some(w) = &self.window {
            w.call(
                "error",
                &serde_json::Value::String(message.into()).to_string(),
            );
        }
    }

    fn handle_ipc(&mut self, body: &str) {
        let msg = match serde_json::from_str::<Ipc>(body) {
            Ok(m) => m,
            Err(e) => {
                log::debug!("bad message from the page: {e}");
                return;
            }
        };
        match msg {
            Ipc::Init => {}
            Ipc::Save { settings } => {
                if let Err(e) = settings.apply(&self.shared) {
                    self.push_error(&e.to_string());
                    return;
                }
                self.save_settings();
            }
            Ipc::Pause { paused } => self.shared.paused.store(paused, Ordering::Relaxed),
            Ipc::Startup { enabled, admin } => {
                if self.startup_busy {
                    return;
                }
                // may wait for a UAC prompt, so it runs off the event loop
                self.startup_busy = true;
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let result = autostart::set(enabled, admin);
                    let _ = proxy.send_event(UserEvent::StartupChanged { admin, result });
                });
            }
        }
        self.push_state();
    }
}

/// Exits the process after the engine thread has handed typing back.
pub fn run(
    shared: Arc<Shared>,
    engine: JoinHandle<()>,
    listener: Option<control::Listener>,
    open_window: bool,
) -> ! {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    let mut event_loop = event_loop;
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory); // no Dock icon
    }

    let proxy = event_loop.create_proxy();
    {
        let p = proxy.clone();
        MenuEvent::set_event_handler(Some(move |e| {
            let _ = p.send_event(UserEvent::Menu(e));
        }));
        let p = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            let _ = p.send_event(UserEvent::Tray(e));
        }));
        if let Some(listener) = listener {
            let p = proxy.clone();
            control::serve(listener, move |cmd| {
                let _ = p.send_event(UserEvent::Control(cmd));
            });
        }
    }

    let mut gui = Gui {
        shared,
        proxy,
        tray: None,
        window: None,
        context: WebContext::new(Some(crate::paths::data_dir().join("webview"))),
        startup: autostart::status(),
        startup_busy: false,
    };
    let mut engine = Some(engine);
    let mut last_status = String::new();

    event_loop.run(move |event, target, flow| {
        let tick = if gui.window.is_some() { 16 } else { 250 };
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(tick));

        match event {
            Event::NewEvents(StartCause::Init) => {
                // macOS only allows creating the icon once the event loop runs
                match Tray::build() {
                    Ok(t) => gui.tray = Some(t),
                    Err(e) => log::warn!("no tray icon: {e}"),
                }
                if open_window {
                    gui.show_window(target);
                }
            }
            Event::UserEvent(UserEvent::Menu(e)) => {
                let Some(t) = &gui.tray else { return };
                if e.id == t.open.id() {
                    gui.show_window(target);
                } else if e.id == t.pause.id() {
                    gui.shared.paused.fetch_xor(true, Ordering::Relaxed);
                    gui.push_state();
                } else if e.id == t.quit.id() {
                    gui.shared.quit.store(true, Ordering::Relaxed);
                }
            }
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            })) => gui.show_window(target),
            Event::UserEvent(UserEvent::Tray(_)) => {}
            Event::UserEvent(UserEvent::Control(control::Command::Show)) => gui.show_window(target),
            Event::UserEvent(UserEvent::Control(control::Command::Quit)) => {
                gui.shared.quit.store(true, Ordering::Relaxed)
            }
            Event::UserEvent(UserEvent::Ipc(body)) => gui.handle_ipc(&body),
            Event::UserEvent(UserEvent::StartupChanged { admin, result }) => {
                gui.startup_busy = false;
                gui.startup = autostart::status();
                match result {
                    // remembered only once it took effect
                    Ok(()) => {
                        write(&gui.shared.settings).run_as_admin = admin;
                        gui.save_settings();
                    }
                    Err(e) => gui.push_error(&e),
                }
                gui.push_state();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => gui.window = None,
            _ => {}
        }

        let status = lock(&gui.shared.status).clone();
        let paused = gui.shared.paused.load(Ordering::Relaxed);
        if let Some(t) = gui.tray.as_mut() {
            t.refresh(&status, paused);
        }
        if status != last_status {
            last_status = status;
            gui.push_state();
        }
        if let Some(w) = gui.window.as_mut() {
            let live = lock(&gui.shared.live).clone();
            let json = serde_json::json!({ "d": live.depths, "h": live.held }).to_string();
            if json != w.last_live {
                w.call("live", &json);
                w.last_live = json;
            }
        }

        if gui.shared.quit.load(Ordering::Relaxed) {
            if let Some(handle) = engine.take() {
                let _ = handle.join();
            }
            gui.window = None;
            gui.tray = None;
            *flow = ControlFlow::Exit;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Shared;
    use openactuation_core::settings::Settings;

    #[test]
    fn only_the_built_in_pages_may_load() {
        assert!(allowed_url(PAGE_URL));
        assert!(allowed_url(&format!("{PAGE_URL}assets/case.webp")));
        assert!(!allowed_url("https://example.com/"));
        assert!(!allowed_url("file:///etc/passwd"));
        assert!(!allowed_url("about:blank"));
        // look-alikes of the page's address
        assert!(!allowed_url(&format!(
            "{}.evil.com/",
            PAGE_URL.trim_end_matches('/')
        )));
        assert!(!allowed_url(&format!("{PAGE_URL}/evil.com")));
        assert!(!allowed_url(&format!("{PAGE_URL}@evil.com")));
    }

    fn view(json: serde_json::Value) -> SettingsView {
        serde_json::from_value(json).unwrap()
    }

    fn base() -> serde_json::Value {
        serde_json::json!({
            "actuation_mm": 1.5, "release_gap_mm": 0.3, "full_travel_mm": 3.6,
            "per_key": {}, "mac_modifiers": "standard", "run_as_admin": false,
        })
    }

    #[test]
    fn settings_go_to_the_keyboard_the_page_showed() {
        let shared = Shared::new(Settings::default(), None);
        let mut json = base();
        json["device_id"] = "kb-a".into();
        // meanwhile, no keyboard (or another one) is connected
        view(json).apply(&shared).unwrap();
        let s = read(&shared.settings);
        assert_eq!(s.device("kb-a").actuation_mm, 1.5);
        assert!(
            !s.devices
                .contains_key(openactuation_core::settings::DEFAULT_DEVICE)
        );
    }

    #[test]
    fn settings_without_a_keyboard_go_to_the_connected_one() {
        let shared = Shared::new(Settings::default(), None);
        view(base()).apply(&shared).unwrap();
        let id = shared.device_id();
        assert_eq!(read(&shared.settings).device(&id).actuation_mm, 1.5);
    }

    #[test]
    fn the_page_sees_which_keyboard_it_edits() {
        let shared = Shared::new(Settings::default(), None);
        let v = serde_json::to_value(SettingsView::of(&shared)).unwrap();
        assert_eq!(v["device_id"], shared.device_id());
    }

    #[test]
    fn invalid_settings_change_nothing() {
        let shared = Shared::new(Settings::default(), None);
        let mut json = base();
        json["actuation_mm"] = 9.0.into();
        assert!(view(json).apply(&shared).is_err());
        assert_eq!(*read(&shared.settings), Settings::default());
    }
}
