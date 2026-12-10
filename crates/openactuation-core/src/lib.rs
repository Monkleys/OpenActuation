//! Device-independent parts of openactuation. No I/O.

pub mod device;
pub mod engine;
pub mod error;
pub mod keys;
pub mod layout;
pub mod settings;

pub use device::{Depths, Device, DeviceInfo, DeviceSource, VendorApp};
pub use error::{Error, Result};
pub use keys::KeyId;
