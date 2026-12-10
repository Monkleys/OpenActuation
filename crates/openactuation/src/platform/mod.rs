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

pub fn running_vendor_app(platform: &dyn Platform, apps: &[VendorApp]) -> Option<&'static str> {
    if apps.is_empty() {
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
    let patterns = |app: &VendorApp| {
        if cfg!(windows) {
            app.windows
        } else if cfg!(target_os = "macos") {
            app.macos
        } else {
            app.linux
        }
    };
    apps.iter()
        .find(|app| patterns(app).iter().any(|p| running(p)))
        .map(|app| app.name)
}
