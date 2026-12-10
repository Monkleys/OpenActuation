//! Keys are typed through a uinput virtual keyboard, so they arrive like a real keyboard's: on
//! X11, Wayland, the console and the lock screen. Needs write access to /dev/uinput
//! (`openactuation udev-rules`).

use super::Platform;
use openactuation_core::keys::{self, KeyId};
use openactuation_core::settings::MacModifiers;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Duration;

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const SYN_REPORT: u16 = 0;
const BUS_VIRTUAL: u16 = 0x06;

// _IOW('U', n, int), _IOW('U', 3, struct uinput_setup), _IO('U', n)
const UI_SET_EVBIT: u32 = 0x4004_5564;
const UI_SET_KEYBIT: u32 = 0x4004_5565;
const UI_DEV_SETUP: u32 = 0x405c_5503;
const UI_DEV_CREATE: u32 = 0x5501;
const UI_DEV_DESTROY: u32 = 0x5502;

#[repr(C)]
struct UinputSetup {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct InputEvent {
    time: libc::timeval,
    kind: u16,
    code: u16,
    value: i32,
}

/// Linux input event codes (KEY_*), as the kernel maps HID usages in hid-input.c.
fn evdev_key(key: KeyId) -> Option<u16> {
    use keys::*;
    #[rustfmt::skip]
    let k = match key {
        A => 30, B => 48, C => 46, D => 32, E => 18, F => 33, G => 34, H => 35, I => 23,
        J => 36, K => 37, L => 38, M => 50, N => 49, O => 24, P => 25, Q => 16, R => 19,
        S => 31, T => 20, U => 22, V => 47, W => 17, X => 45, Y => 21, Z => 44,
        DIGIT_1 => 2, DIGIT_2 => 3, DIGIT_3 => 4, DIGIT_4 => 5, DIGIT_5 => 6,
        DIGIT_6 => 7, DIGIT_7 => 8, DIGIT_8 => 9, DIGIT_9 => 10, DIGIT_0 => 11,
        ENTER => 28, ESC => 1, BACKSPACE => 14, TAB => 15, SPACE => 57,
        MINUS => 12, EQUAL => 13, LEFT_BRACKET => 26, RIGHT_BRACKET => 27,
        BACKSLASH => 43, ISO_HASH => 43, SEMICOLON => 39, QUOTE => 40, GRAVE => 41,
        COMMA => 51, PERIOD => 52, SLASH => 53, CAPS_LOCK => 58,
        F1 => 59, F2 => 60, F3 => 61, F4 => 62, F5 => 63, F6 => 64,
        F7 => 65, F8 => 66, F9 => 67, F10 => 68, F11 => 87, F12 => 88,
        PRINT_SCREEN => 99, SCROLL_LOCK => 70, PAUSE => 119,
        INSERT => 110, HOME => 102, PAGE_UP => 104, DELETE => 111, END => 107, PAGE_DOWN => 109,
        RIGHT => 106, LEFT => 105, DOWN => 108, UP => 103,
        NUM_LOCK => 69, NUMPAD_SLASH => 98, NUMPAD_STAR => 55, NUMPAD_MINUS => 74,
        NUMPAD_PLUS => 78, NUMPAD_ENTER => 96,
        NUMPAD_1 => 79, NUMPAD_2 => 80, NUMPAD_3 => 81, NUMPAD_4 => 75, NUMPAD_5 => 76,
        NUMPAD_6 => 77, NUMPAD_7 => 71, NUMPAD_8 => 72, NUMPAD_9 => 73, NUMPAD_0 => 82,
        NUMPAD_PERIOD => 83, ISO_BACKSLASH => 86, MENU => 127,
        LEFT_CTRL => 29, LEFT_SHIFT => 42, LEFT_ALT => 56, LEFT_WIN => 125,
        RIGHT_CTRL => 97, RIGHT_SHIFT => 54, RIGHT_ALT => 100, RIGHT_WIN => 126,
        _ => return None,
    };
    Some(k)
}

fn ioctl(file: &File, request: u32, arg: libc::c_ulong) -> io::Result<()> {
    // SAFETY: every request used here takes an int or a pointer to a live struct of the size
    // encoded in the request.
    if unsafe { libc::ioctl(file.as_raw_fd(), request as _, arg) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

struct VirtualKeyboard {
    file: File,
}

impl VirtualKeyboard {
    fn create() -> io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uinput")?;
        ioctl(&file, UI_SET_EVBIT, EV_KEY.into())?;
        ioctl(&file, UI_SET_EVBIT, EV_SYN.into())?;
        for code in keys::KEYS.iter().filter_map(|k| evdev_key(k.id)) {
            ioctl(&file, UI_SET_KEYBIT, code.into())?;
        }
        let mut setup = UinputSetup {
            bustype: BUS_VIRTUAL,
            vendor: 0,
            product: 0,
            version: 1,
            name: [0; 80],
            ff_effects_max: 0,
        };
        let name = b"openactuation virtual keyboard";
        setup.name[..name.len()].copy_from_slice(name);
        ioctl(&file, UI_DEV_SETUP, &raw const setup as libc::c_ulong)?;
        ioctl(&file, UI_DEV_CREATE, 0)?;
        log::debug!("created the uinput keyboard");
        Ok(Self { file })
    }

    fn emit(&mut self, events: &[(u16, u16, i32)]) -> io::Result<()> {
        let events: Vec<InputEvent> = events
            .iter()
            .map(|&(kind, code, value)| InputEvent {
                time: libc::timeval {
                    tv_sec: 0,
                    tv_usec: 0,
                },
                kind,
                code,
                value,
            })
            .collect();
        // SAFETY: `InputEvent` is the kernel's `struct input_event`, plain data with no padding
        // on the platforms Linux supports.
        let bytes = unsafe {
            std::slice::from_raw_parts(
                events.as_ptr().cast::<u8>(),
                std::mem::size_of_val(events.as_slice()),
            )
        };
        self.file.write_all(bytes)
    }
}

impl Drop for VirtualKeyboard {
    fn drop(&mut self) {
        let _ = ioctl(&self.file, UI_DEV_DESTROY, 0);
    }
}

#[derive(Default)]
pub struct Linux {
    // created when first needed and again after a failed write
    keyboard: RefCell<Option<VirtualKeyboard>>,
}

impl Linux {
    fn ensure_keyboard(&self) -> io::Result<()> {
        let mut keyboard = self.keyboard.borrow_mut();
        if keyboard.is_none() {
            *keyboard = Some(VirtualKeyboard::create()?);
        }
        Ok(())
    }
}

impl Platform for Linux {
    fn send(&mut self, key: KeyId, down: bool, repeat: bool, _: MacModifiers) {
        let Some(code) = evdev_key(key) else {
            return;
        };
        let value = match (down, repeat) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        };
        if let Err(e) = self.ensure_keyboard() {
            log::debug!("no virtual keyboard: {e}");
            return;
        }
        let keyboard = self.keyboard.get_mut();
        let written = keyboard
            .as_mut()
            .map(|k| k.emit(&[(EV_KEY, code, value), (EV_SYN, SYN_REPORT, 0)]));
        if let Some(Err(e)) = written {
            log::warn!("cannot type {}: {e}", key.name());
            *keyboard = None;
        }
    }

    /// Desktops repeat keys themselves and ignore repeat events; the console uses them. These
    /// are the kernel's defaults.
    fn repeat_timing(&self) -> (Duration, Duration) {
        (Duration::from_millis(250), Duration::from_millis(33))
    }

    fn input_ready(&self) -> Result<(), String> {
        self.ensure_keyboard().map_err(|e| {
            format!("cannot create a virtual keyboard ({e}); see `openactuation udev-rules`")
        })
    }

    fn screen_locked(&self) -> bool {
        false
    }

    fn types_when_locked(&self) -> bool {
        true
    }

    fn processes(&self) -> Vec<String> {
        let Ok(dir) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };
        dir.flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_digit())
            })
            .filter_map(|e| std::fs::read_to_string(e.path().join("comm")).ok())
            .map(|comm| comm.trim_end().to_string())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_typeable_key_has_a_code() {
        let missing: Vec<_> = keys::KEYS
            .iter()
            .filter(|k| k.id != keys::FN && evdev_key(k.id).is_none())
            .map(|k| k.name)
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn struct_layout_matches_the_kernel() {
        assert_eq!(std::mem::size_of::<UinputSetup>(), 92);
        assert_eq!(std::mem::size_of::<InputEvent>(), 24);
    }
}
