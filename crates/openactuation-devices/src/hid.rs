use hidapi::{HidApi, HidDevice, HidError};
use openactuation_core::error::Error;
use std::collections::BTreeSet;
use std::ffi::CString;

#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    pub interface: Option<i32>,
    /// (usage page, usage)
    pub usage: Option<(u16, u16)>,
}

/// Each path once: macOS lists every collection of an interface under one path.
pub fn paths(api: &HidApi, vendor_id: u16, product_id: u16, filter: Filter) -> Vec<CString> {
    let set: BTreeSet<CString> = api
        .device_list()
        .filter(|d| (d.vendor_id(), d.product_id()) == (vendor_id, product_id))
        .filter(|d| filter.interface.is_none_or(|i| d.interface_number() == i))
        .filter(|d| {
            filter
                .usage
                .is_none_or(|u| (d.usage_page(), d.usage()) == u)
        })
        .map(|d| d.path().to_owned())
        .collect();
    set.into_iter().collect()
}

pub fn open(api: &HidApi, path: &CString) -> Result<HidDevice, Error> {
    api.open_path(path).map_err(|e| opening(&e))
}

pub fn opening(e: &HidError) -> Error {
    let msg = e.to_string();
    let lower = msg.to_lowercase();
    if lower.contains("access")
        || lower.contains("denied")
        || lower.contains("permission")
        || lower.contains("privilege")
    {
        Error::PermissionDenied(msg)
    } else {
        Error::Device(msg)
    }
}

/// Reads and writes only fail when the device is gone.
pub fn io(e: HidError) -> Error {
    Error::Disconnected(e.to_string())
}
