//! See docs/adding-a-keyboard.md.

use crate::error::Result;
use crate::keys::KeyId;
use crate::layout::Layout;
use serde::Serialize;
use std::collections::BTreeMap;

/// Every key that is down, with its depth: 0 to 255 (the sensor's limit).
pub type Depths = BTreeMap<KeyId, u8>;

/// Vendor software that drives the keyboard itself. The app pauses while it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VendorApp {
    pub name: &'static str,
    /// Process names, such as `RazerAppEngine.exe`.
    pub windows: &'static [&'static str],
    /// Substrings of process paths.
    pub macos: &'static [&'static str],
    /// Process names as in `/proc/<pid>/comm`, which cuts them to 15 characters.
    pub linux: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceInfo {
    /// Stable; settings are stored under it.
    pub id: &'static str,
    pub name: &'static str,
    pub vendor_id: u16,
    pub product_id: u16,
    pub layout: Layout,
    /// Travel in mm that depth 255 corresponds to; the default for new settings.
    pub full_travel_mm: f64,
    pub vendor_apps: &'static [VendorApp],
}

/// After `take_over` the keyboard reports depth and doesn't type. `hand_back` must always work:
/// it runs on every exit path, including panics.
pub trait Device: Send {
    fn info(&self) -> &DeviceInfo;
    fn take_over(&mut self) -> Result<()>;
    fn hand_back(&mut self) -> Result<()>;
    /// Waits up to `timeout_ms`. `read(0)` must return immediately.
    fn read(&mut self, timeout_ms: i32) -> Result<Option<Depths>>;
    /// Called every few seconds while idle, for keyboards that drop the take-over after sleep
    /// or a replug.
    fn keep_alive(&mut self) -> Result<()> {
        self.take_over()
    }
}

pub trait DeviceSource: Send {
    /// Opens a keyboard without taking it over.
    fn detect(&mut self) -> Result<Box<dyn Device>>;
    /// Returns how many keyboards were handed back.
    fn hand_back_all(&mut self) -> Result<usize>;
}
