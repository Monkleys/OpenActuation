//! Keyboard drivers. To add one, see docs/adding-a-keyboard.md.

pub mod hid;
pub mod probe;
pub mod razer;

use hidapi::HidApi;
use openactuation_core::device::{Device, DeviceSource};
use openactuation_core::error::{Error, Result};
use openactuation_core::keys::KeyId;

/// Drivers are HID only.
pub trait Driver: Sync {
    fn name(&self) -> &'static str;
    /// (vendor id, product id) of every model the driver handles.
    fn usb_ids(&self) -> &'static [(u16, u16)];
    fn supports(&self, vendor_id: u16, product_id: u16) -> bool {
        self.usb_ids().contains(&(vendor_id, product_id))
    }
    fn open(&self, api: &HidApi, vendor_id: u16, product_id: u16) -> Result<Box<dyn Device>>;
}

pub static DRIVERS: &[&dyn Driver] = &[&razer::huntsman_v2_analog::Driver];

/// hidapi allows one `HidApi` per process, so this owns it.
pub struct Registry {
    api: HidApi,
}

impl Registry {
    pub fn new() -> Result<Self> {
        HidApi::new()
            .map(|api| Self { api })
            .map_err(|e| Error::Device(format!("cannot start HID: {e}")))
    }

    fn connected(&mut self) -> Result<Vec<(&'static dyn Driver, u16, u16)>> {
        self.api
            .refresh_devices()
            .map_err(|e| Error::Device(e.to_string()))?;
        let mut found: Vec<(&'static dyn Driver, u16, u16)> = Vec::new();
        for info in self.api.device_list() {
            let (vid, pid) = (info.vendor_id(), info.product_id());
            if found.iter().any(|&(_, v, p)| (v, p) == (vid, pid)) {
                continue; // a keyboard lists several HID interfaces
            }
            if let Some(driver) = DRIVERS.iter().find(|d| d.supports(vid, pid)) {
                found.push((*driver, vid, pid));
            }
        }
        Ok(found)
    }
}

impl DeviceSource for Registry {
    /// With several connected, only the first is used.
    fn detect(&mut self) -> Result<Box<dyn Device>> {
        let found = self.connected()?;
        let &(driver, vid, pid) = found.first().ok_or(Error::NotFound)?;
        if found.len() > 1 {
            log::warn!(
                "{} supported keyboards connected; using {}",
                found.len(),
                driver.name()
            );
        }
        log::info!("found {} ({vid:04x}:{pid:04x})", driver.name());
        driver.open(&self.api, vid, pid)
    }

    fn hand_back_all(&mut self) -> Result<usize> {
        let mut count = 0;
        for (driver, vid, pid) in self.connected()? {
            driver.open(&self.api, vid, pid)?.hand_back()?;
            count += 1;
        }
        Ok(count)
    }
}

pub fn supported() -> Vec<&'static str> {
    DRIVERS.iter().map(|d| d.name()).collect()
}

/// udev rules giving the logged-in user access to every supported keyboard and to uinput.
pub fn udev_rules() -> String {
    let mut rules = String::from(
        "# openactuation: lets the logged-in user use supported keyboards and type through uinput\n\
         KERNEL==\"uinput\", SUBSYSTEM==\"misc\", OPTIONS+=\"static_node=uinput\", TAG+=\"uaccess\"\n",
    );
    for driver in DRIVERS {
        for (vid, pid) in driver.usb_ids() {
            rules.push_str(&format!(
                "# {}\nKERNEL==\"hidraw*\", SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"{vid:04x}\", \
                 ATTRS{{idProduct}}==\"{pid:04x}\", TAG+=\"uaccess\"\n",
                driver.name()
            ));
        }
    }
    rules
}

/// Settings files before version 3 belonged to the Huntsman V2 Analog.
pub fn legacy_settings() -> openactuation_core::settings::Legacy<'static> {
    fn key(n: u16) -> Option<KeyId> {
        u8::try_from(n)
            .ok()
            .and_then(razer::huntsman_v2_analog::key_id)
    }
    openactuation_core::settings::Legacy {
        device: razer::huntsman_v2_analog::DEVICE_ID,
        key: &key,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn packaged_udev_rules_are_current() {
        assert_eq!(
            include_str!("../../../packaging/linux/70-openactuation.rules"),
            super::udev_rules(),
            "regenerate packaging/linux/70-openactuation.rules with `openactuation udev-rules`"
        );
    }
}
