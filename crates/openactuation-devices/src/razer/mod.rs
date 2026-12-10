//! Razer's 90-byte command reports.

pub mod huntsman_v2_analog;

use openactuation_core::device::VendorApp;

pub const VENDOR_ID: u16 = 0x1532;

pub const SYNAPSE: VendorApp = VendorApp {
    name: "Razer Synapse",
    windows: &["RazerAppEngine.exe", "Razer Synapse 3.exe"],
    macos: &["Razer Synapse.app/Contents/MacOS/"],
    linux: &[],
};

/// Command class 0x00, id 0x04.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    Normal = 0x00,
    /// The keyboard reports depth and the host types.
    Driver = 0x03,
}

const REPORT_LEN: usize = 90;

/// With the leading report ID byte (0) that hidapi expects.
pub fn command(class: u8, id: u8, args: &[u8]) -> [u8; REPORT_LEN + 1] {
    let mut buf = [0u8; REPORT_LEN + 1];
    let r = &mut buf[1..];
    r[1] = 0x0D; // transaction id, as Synapse sends it
    r[5] = args.len() as u8;
    r[6] = class;
    r[7] = id;
    r[8..8 + args.len()].copy_from_slice(args);
    r[88] = r[2..88].iter().fold(0, |acc, b| acc ^ b);
    buf
}

pub fn set_mode(mode: Mode) -> [u8; REPORT_LEN + 1] {
    command(0x00, 0x04, &[mode as u8, 0x00])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_mode_matches_capture() {
        // Captured from Razer Synapse when it quits (USB SET_REPORT to interface 3).
        let r = set_mode(Mode::Normal);
        assert_eq!(r.len(), 91);
        assert_eq!(
            &r[1..10],
            &[0x00, 0x0D, 0x00, 0x00, 0x00, 0x02, 0x00, 0x04, 0x00]
        );
        assert_eq!(r[89], 0x06);
        assert!(r[10..89].iter().all(|&b| b == 0));
    }

    #[test]
    fn driver_mode_checksum() {
        let r = set_mode(Mode::Driver);
        assert_eq!(r[9], 0x03);
        assert_eq!(r[89], 0x02 ^ 0x04 ^ 0x03);
    }
}
