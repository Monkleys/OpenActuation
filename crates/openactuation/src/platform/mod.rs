use openactuation_core::device::VendorApp;
use openactuation_core::keys::KeyId;
use openactuation_core::settings::MacModifiers;
use std::time::Duration;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::Windows as Native;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use self::macos::MacOs as Native;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::Linux as Native;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
compile_error!("openactuation supports Windows, macOS and Linux.");

/// Not `Send`: macOS event sources must stay on the thread that made them.
pub trait Platform {
    fn send(&mut self, key: KeyId, down: bool, repeat: bool, modifiers: MacModifiers);
    /// Typed keys don't auto-repeat, so the engine repeats them at the OS's delay and interval.
    fn repeat_timing(&self) -> (Duration, Duration);
    /// `Err(reason)` when typed keys wouldn't arrive.
    fn input_ready(&self) -> Result<(), String>;
    fn screen_locked(&self) -> bool;
    fn types_when_locked(&self) -> bool;
    /// Process names on Windows and Linux, paths on macOS.
    fn processes(&self) -> Vec<String>;
}

#[allow(clippy::default_constructed_unit_structs)] // a unit struct on Windows only
pub fn native() -> Box<dyn Platform> {
    Box::new(Native::default())
}

/// Lists processes only if a vendor app has something to look for on this OS: this runs every
/// second.
pub fn running_vendor_app(platform: &dyn Platform, apps: &[VendorApp]) -> Option<&'static str> {
    let patterns = |app: &VendorApp| {
        if cfg!(windows) {
            app.windows
        } else if cfg!(target_os = "macos") {
            app.macos
        } else {
            app.linux
        }
    };
    if apps.iter().all(|app| patterns(app).is_empty()) {
        return None;
    }
    let processes = platform.processes();
    let running = |pattern: &str| {
        processes.iter().any(|p| {
            if cfg!(windows) {
                p.eq_ignore_ascii_case(pattern)
            } else if cfg!(target_os = "macos") {
                p.contains(pattern)
            } else {
                p == pattern
            }
        })
    };
    apps.iter()
        .find(|app| patterns(app).iter().any(|p| running(p)))
        .map(|app| app.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Counting {
        listed: Cell<usize>,
        names: Vec<String>,
    }

    impl Platform for Counting {
        fn send(&mut self, _: KeyId, _: bool, _: bool, _: MacModifiers) {}
        fn repeat_timing(&self) -> (Duration, Duration) {
            (Duration::ZERO, Duration::ZERO)
        }
        fn input_ready(&self) -> Result<(), String> {
            Ok(())
        }
        fn screen_locked(&self) -> bool {
            false
        }
        fn types_when_locked(&self) -> bool {
            false
        }
        fn processes(&self) -> Vec<String> {
            self.listed.set(self.listed.get() + 1);
            self.names.clone()
        }
    }

    const EVERYWHERE: VendorApp = VendorApp {
        name: "Vendor",
        windows: &["Vendor.exe"],
        macos: &["Vendor.app/"],
        linux: &["vendor"],
    };
    const NOT_HERE: VendorApp = VendorApp {
        name: "Elsewhere",
        windows: &[],
        macos: &[],
        linux: &[],
    };

    fn running(names: &[&str]) -> Counting {
        Counting {
            listed: Cell::new(0),
            names: names.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn finds_a_running_vendor_app() {
        let name = if cfg!(windows) {
            "VENDOR.EXE"
        } else if cfg!(target_os = "macos") {
            "/Applications/Vendor.app/Contents/MacOS/Vendor"
        } else {
            "vendor"
        };
        let p = running(&[name]);
        assert_eq!(running_vendor_app(&p, &[EVERYWHERE]), Some("Vendor"));
        assert_eq!(
            running_vendor_app(&running(&["other"]), &[EVERYWHERE]),
            None
        );
    }

    #[test]
    fn does_not_list_processes_with_nothing_to_look_for() {
        let p = running(&["anything"]);
        assert_eq!(running_vendor_app(&p, &[]), None);
        assert_eq!(running_vendor_app(&p, &[NOT_HERE]), None);
        assert_eq!(p.listed.get(), 0);
    }
}
