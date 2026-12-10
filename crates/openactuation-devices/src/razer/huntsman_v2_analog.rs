//! Protocol: docs/devices/razer-huntsman-v2-analog.md.

use super::{Mode, SYNAPSE, VENDOR_ID};
use crate::hid::{self, Filter};
use hidapi::{HidApi, HidDevice};
use openactuation_core::device::{Depths, Device, DeviceInfo};
use openactuation_core::error::{Error, Result};
use openactuation_core::keys::{self, KeyId};
use openactuation_core::layout;

pub const DEVICE_ID: &str = "razer-huntsman-v2-analog";
pub const PRODUCT_ID: u16 = 0x0266;
const CONTROL_INTERFACE: i32 = 3;
const STREAM_INTERFACE: i32 = 1;
const DEPTH_REPORT: u8 = 0x07;

/// The keyboard reports keys by AT-101 position number.
#[rustfmt::skip]
const KEY_MAP: &[(u8, KeyId)] = &[
    (1, keys::GRAVE),
    (2, keys::DIGIT_1),
    (3, keys::DIGIT_2),
    (4, keys::DIGIT_3),
    (5, keys::DIGIT_4),
    (6, keys::DIGIT_5),
    (7, keys::DIGIT_6),
    (8, keys::DIGIT_7),
    (9, keys::DIGIT_8),
    (10, keys::DIGIT_9),
    (11, keys::DIGIT_0),
    (12, keys::MINUS),
    (13, keys::EQUAL),
    (15, keys::BACKSPACE),
    (16, keys::TAB),
    (17, keys::Q),
    (18, keys::W),
    (19, keys::E),
    (20, keys::R),
    (21, keys::T),
    (22, keys::Y),
    (23, keys::U),
    (24, keys::I),
    (25, keys::O),
    (26, keys::P),
    (27, keys::LEFT_BRACKET),
    (28, keys::RIGHT_BRACKET),
    (29, keys::BACKSLASH),
    (30, keys::CAPS_LOCK),
    (31, keys::A),
    (32, keys::S),
    (33, keys::D),
    (34, keys::F),
    (35, keys::G),
    (36, keys::H),
    (37, keys::J),
    (38, keys::K),
    (39, keys::L),
    (40, keys::SEMICOLON),
    (41, keys::QUOTE),
    (42, keys::ISO_HASH),
    (43, keys::ENTER),
    (44, keys::LEFT_SHIFT),
    (45, keys::ISO_BACKSLASH),
    (46, keys::Z),
    (47, keys::X),
    (48, keys::C),
    (49, keys::V),
    (50, keys::B),
    (51, keys::N),
    (52, keys::M),
    (53, keys::COMMA),
    (54, keys::PERIOD),
    (55, keys::SLASH),
    (57, keys::RIGHT_SHIFT),
    (58, keys::LEFT_CTRL),
    (59, keys::FN),
    (60, keys::LEFT_ALT),
    (61, keys::SPACE),
    (62, keys::RIGHT_ALT),
    (64, keys::RIGHT_CTRL),
    (75, keys::INSERT),
    (76, keys::DELETE),
    (79, keys::LEFT),
    (80, keys::HOME),
    (81, keys::END),
    (83, keys::UP),
    (84, keys::DOWN),
    (85, keys::PAGE_UP),
    (86, keys::PAGE_DOWN),
    (89, keys::RIGHT),
    (90, keys::NUM_LOCK),
    (91, keys::NUMPAD_7),
    (92, keys::NUMPAD_4),
    (93, keys::NUMPAD_1),
    (95, keys::NUMPAD_SLASH),
    (96, keys::NUMPAD_8),
    (97, keys::NUMPAD_5),
    (98, keys::NUMPAD_2),
    (99, keys::NUMPAD_0),
    (100, keys::NUMPAD_STAR),
    (101, keys::NUMPAD_9),
    (102, keys::NUMPAD_6),
    (103, keys::NUMPAD_3),
    (104, keys::NUMPAD_PERIOD),
    (105, keys::NUMPAD_MINUS),
    (106, keys::NUMPAD_PLUS),
    (108, keys::NUMPAD_ENTER),
    (110, keys::ESC),
    (112, keys::F1),
    (113, keys::F2),
    (114, keys::F3),
    (115, keys::F4),
    (116, keys::F5),
    (117, keys::F6),
    (118, keys::F7),
    (119, keys::F8),
    (120, keys::F9),
    (121, keys::F10),
    (122, keys::F11),
    (123, keys::F12),
    (124, keys::PRINT_SCREEN),
    (125, keys::SCROLL_LOCK),
    (126, keys::PAUSE),
    (127, keys::LEFT_WIN),
    (128, keys::RIGHT_WIN),
    (129, keys::MENU),
];

pub fn key_id(at101: u8) -> Option<KeyId> {
    KEY_MAP.iter().find(|(n, _)| *n == at101).map(|(_, id)| *id)
}

/// `07 (key depth)*`, zero padded.
pub fn parse_report(report: &[u8]) -> Option<Depths> {
    let (&id, pairs) = report.split_first()?;
    if id != DEPTH_REPORT {
        return None;
    }
    Some(
        pairs
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|&&[key, _]| key != 0)
            .filter_map(|&[key, depth]| key_id(key).map(|k| (k, depth)))
            .collect(),
    )
}

pub struct Driver;

impl crate::Driver for Driver {
    fn name(&self) -> &'static str {
        "Razer Huntsman V2 Analog"
    }

    fn usb_ids(&self) -> &'static [(u16, u16)] {
        &[(VENDOR_ID, PRODUCT_ID)]
    }

    fn open(&self, api: &HidApi, vendor_id: u16, product_id: u16) -> Result<Box<dyn Device>> {
        let control_filter = Filter {
            interface: Some(CONTROL_INTERFACE),
            usage: None,
        };
        let stream_filter = Filter {
            interface: Some(STREAM_INTERFACE),
            usage: Some((0x01, 0x00)),
        };
        let control = hid::paths(api, vendor_id, product_id, control_filter)
            .first()
            .map(|p| hid::open(api, p))
            .ok_or_else(|| Error::Device("control interface not found".into()))??;
        let streams = hid::paths(api, vendor_id, product_id, stream_filter)
            .iter()
            .map(|p| hid::open(api, p))
            .collect::<Result<Vec<_>>>()?;
        if streams.is_empty() {
            return Err(Error::Device("depth interface not found".into()));
        }
        Ok(Box::new(HuntsmanV2Analog {
            info: DeviceInfo {
                id: DEVICE_ID,
                name: "Razer Huntsman V2 Analog",
                vendor_id,
                product_id,
                layout: layout::ansi_full_size(),
                full_travel_mm: 3.6,
                vendor_apps: &[SYNAPSE],
            },
            control,
            streams,
            active: None,
        }))
    }
}

pub struct HuntsmanV2Analog {
    info: DeviceInfo,
    control: HidDevice,
    /// On Windows interface 1 is several collections and only one sends depth reports. Reading
    /// the others with a timeout falls behind the ~700 reports/s, so only that one is read.
    streams: Vec<HidDevice>,
    active: Option<usize>,
}

impl HuntsmanV2Analog {
    fn set_mode(&self, mode: Mode) -> Result<()> {
        self.control
            .send_feature_report(&super::set_mode(mode))
            .map_err(hid::io)
    }
}

impl Device for HuntsmanV2Analog {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn take_over(&mut self) -> Result<()> {
        self.set_mode(Mode::Driver)
    }

    fn hand_back(&mut self) -> Result<()> {
        self.set_mode(Mode::Normal)
    }

    fn read(&mut self, timeout_ms: i32) -> Result<Option<Depths>> {
        let mut buf = [0u8; 64];
        if let Some(i) = self.active {
            let n = self.streams[i]
                .read_timeout(&mut buf, timeout_ms)
                .map_err(hid::io)?;
            return Ok(parse_report(&buf[..n]));
        }
        for (i, dev) in self.streams.iter().enumerate() {
            let n = dev.read_timeout(&mut buf, 0).map_err(hid::io)?;
            if let Some(depths) = parse_report(&buf[..n]) {
                self.active = Some(i);
                return Ok(Some(depths));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pairs_and_ignores_padding() {
        let mut rep = vec![0x07, 32, 0xd2, 33, 0x04];
        rep.resize(64, 0);
        let d = parse_report(&rep).unwrap();
        assert_eq!(
            d.into_iter().collect::<Vec<_>>(),
            vec![(keys::D, 0x04), (keys::S, 0xd2)]
        );
    }

    #[test]
    fn empty_report_means_all_released() {
        assert!(parse_report(&[0x07, 0, 0, 0, 0]).unwrap().is_empty());
    }

    #[test]
    fn other_reports_are_ignored() {
        assert!(parse_report(&[0x04, 32, 0xd2]).is_none());
        assert!(parse_report(&[]).is_none());
    }

    #[test]
    fn every_key_on_the_board_is_mapped() {
        // every position seen when pressing each key of the board once
        let seen = [
            110, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 1, 2,
            3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 75, 80, 85, 90, 95, 100, 105, 16, 17, 18, 19,
            20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 76, 81, 86, 91, 96, 101, 106, 30, 31, 32, 33,
            34, 35, 36, 37, 38, 39, 40, 41, 43, 92, 97, 102, 44, 46, 47, 48, 49, 50, 51, 52, 53,
            54, 55, 57, 83, 93, 98, 103, 108, 58, 127, 60, 61, 62, 59, 129, 64, 79, 84, 89, 99,
            104,
        ];
        let layout = layout::ansi_full_size();
        for pos in seen {
            let id = key_id(pos).unwrap_or_else(|| panic!("position {pos} not mapped"));
            assert!(layout.contains(id), "{} is not in the layout", id.name());
        }
    }

    #[test]
    fn map_is_one_to_one() {
        let mut ids: Vec<_> = KEY_MAP.iter().map(|(_, id)| *id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), KEY_MAP.len());
    }
}
