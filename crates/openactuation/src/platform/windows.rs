use super::Platform;
use openactuation_core::keys::{self, KeyId};
use openactuation_core::settings::MacModifiers;
use std::time::Duration;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETKEYBOARDDELAY, SPI_GETKEYBOARDSPEED, SystemParametersInfoW,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WinKey {
    /// Set-1 scan code and the extended (E0) flag.
    Scan(u16, bool),
    /// For keys without a usable scan code (Pause).
    Vk(u16),
}

fn win_key(key: KeyId) -> Option<WinKey> {
    use keys::*;
    #[rustfmt::skip]
    let k = match key {
        A => WinKey::Scan(0x1E, false),
        B => WinKey::Scan(0x30, false),
        C => WinKey::Scan(0x2E, false),
        D => WinKey::Scan(0x20, false),
        E => WinKey::Scan(0x12, false),
        F => WinKey::Scan(0x21, false),
        G => WinKey::Scan(0x22, false),
        H => WinKey::Scan(0x23, false),
        I => WinKey::Scan(0x17, false),
        J => WinKey::Scan(0x24, false),
        K => WinKey::Scan(0x25, false),
        L => WinKey::Scan(0x26, false),
        M => WinKey::Scan(0x32, false),
        N => WinKey::Scan(0x31, false),
        O => WinKey::Scan(0x18, false),
        P => WinKey::Scan(0x19, false),
        Q => WinKey::Scan(0x10, false),
        R => WinKey::Scan(0x13, false),
        S => WinKey::Scan(0x1F, false),
        T => WinKey::Scan(0x14, false),
        U => WinKey::Scan(0x16, false),
        V => WinKey::Scan(0x2F, false),
        W => WinKey::Scan(0x11, false),
        X => WinKey::Scan(0x2D, false),
        Y => WinKey::Scan(0x15, false),
        Z => WinKey::Scan(0x2C, false),
        DIGIT_1 => WinKey::Scan(0x02, false),
        DIGIT_2 => WinKey::Scan(0x03, false),
        DIGIT_3 => WinKey::Scan(0x04, false),
        DIGIT_4 => WinKey::Scan(0x05, false),
        DIGIT_5 => WinKey::Scan(0x06, false),
        DIGIT_6 => WinKey::Scan(0x07, false),
        DIGIT_7 => WinKey::Scan(0x08, false),
        DIGIT_8 => WinKey::Scan(0x09, false),
        DIGIT_9 => WinKey::Scan(0x0A, false),
        DIGIT_0 => WinKey::Scan(0x0B, false),
        ENTER => WinKey::Scan(0x1C, false),
        ESC => WinKey::Scan(0x01, false),
        BACKSPACE => WinKey::Scan(0x0E, false),
        TAB => WinKey::Scan(0x0F, false),
        SPACE => WinKey::Scan(0x39, false),
        MINUS => WinKey::Scan(0x0C, false),
        EQUAL => WinKey::Scan(0x0D, false),
        LEFT_BRACKET => WinKey::Scan(0x1A, false),
        RIGHT_BRACKET => WinKey::Scan(0x1B, false),
        BACKSLASH => WinKey::Scan(0x2B, false),
        ISO_HASH => WinKey::Scan(0x2B, false),
        SEMICOLON => WinKey::Scan(0x27, false),
        QUOTE => WinKey::Scan(0x28, false),
        GRAVE => WinKey::Scan(0x29, false),
        COMMA => WinKey::Scan(0x33, false),
        PERIOD => WinKey::Scan(0x34, false),
        SLASH => WinKey::Scan(0x35, false),
        CAPS_LOCK => WinKey::Scan(0x3A, false),
        F1 => WinKey::Scan(0x3B, false),
        F2 => WinKey::Scan(0x3C, false),
        F3 => WinKey::Scan(0x3D, false),
        F4 => WinKey::Scan(0x3E, false),
        F5 => WinKey::Scan(0x3F, false),
        F6 => WinKey::Scan(0x40, false),
        F7 => WinKey::Scan(0x41, false),
        F8 => WinKey::Scan(0x42, false),
        F9 => WinKey::Scan(0x43, false),
        F10 => WinKey::Scan(0x44, false),
        F11 => WinKey::Scan(0x57, false),
        F12 => WinKey::Scan(0x58, false),
        PRINT_SCREEN => WinKey::Scan(0x37, true),
        SCROLL_LOCK => WinKey::Scan(0x46, false),
        PAUSE => WinKey::Vk(0x13),
        INSERT => WinKey::Scan(0x52, true),
        HOME => WinKey::Scan(0x47, true),
        PAGE_UP => WinKey::Scan(0x49, true),
        DELETE => WinKey::Scan(0x53, true),
        END => WinKey::Scan(0x4F, true),
        PAGE_DOWN => WinKey::Scan(0x51, true),
        RIGHT => WinKey::Scan(0x4D, true),
        LEFT => WinKey::Scan(0x4B, true),
        DOWN => WinKey::Scan(0x50, true),
        UP => WinKey::Scan(0x48, true),
        NUM_LOCK => WinKey::Scan(0x45, true),
        NUMPAD_SLASH => WinKey::Scan(0x35, true),
        NUMPAD_STAR => WinKey::Scan(0x37, false),
        NUMPAD_MINUS => WinKey::Scan(0x4A, false),
        NUMPAD_PLUS => WinKey::Scan(0x4E, false),
        NUMPAD_ENTER => WinKey::Scan(0x1C, true),
        NUMPAD_1 => WinKey::Scan(0x4F, false),
        NUMPAD_2 => WinKey::Scan(0x50, false),
        NUMPAD_3 => WinKey::Scan(0x51, false),
        NUMPAD_4 => WinKey::Scan(0x4B, false),
        NUMPAD_5 => WinKey::Scan(0x4C, false),
        NUMPAD_6 => WinKey::Scan(0x4D, false),
        NUMPAD_7 => WinKey::Scan(0x47, false),
        NUMPAD_8 => WinKey::Scan(0x48, false),
        NUMPAD_9 => WinKey::Scan(0x49, false),
        NUMPAD_0 => WinKey::Scan(0x52, false),
        NUMPAD_PERIOD => WinKey::Scan(0x53, false),
        ISO_BACKSLASH => WinKey::Scan(0x56, false),
        MENU => WinKey::Scan(0x5D, true),
        LEFT_CTRL => WinKey::Scan(0x1D, false),
        LEFT_SHIFT => WinKey::Scan(0x2A, false),
        LEFT_ALT => WinKey::Scan(0x38, false),
        LEFT_WIN => WinKey::Scan(0x5B, true),
        RIGHT_CTRL => WinKey::Scan(0x1D, true),
        RIGHT_SHIFT => WinKey::Scan(0x36, false),
        RIGHT_ALT => WinKey::Scan(0x38, true),
        RIGHT_WIN => WinKey::Scan(0x5C, true),
        _ => return None,
    };
    Some(k)
}

#[derive(Default)]
pub struct Windows;

impl Platform for Windows {
    fn send(&mut self, key: KeyId, down: bool, _repeat: bool, _modifiers: MacModifiers) {
        let up = if down { 0 } else { KEYEVENTF_KEYUP };
        let ki = match win_key(key) {
            Some(WinKey::Scan(scan, ext)) => KEYBDINPUT {
                wVk: 0,
                wScan: scan,
                dwFlags: KEYEVENTF_SCANCODE | up | if ext { KEYEVENTF_EXTENDEDKEY } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
            Some(WinKey::Vk(vk)) => KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: up,
                time: 0,
                dwExtraInfo: 0,
            },
            None => return,
        };
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki },
        };
        // SAFETY: one initialised INPUT and its size.
        if unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) } != 1 {
            log::debug!(
                "SendInput rejected {}: {}",
                key.name(),
                std::io::Error::last_os_error()
            );
        }
    }

    fn repeat_timing(&self) -> (Duration, Duration) {
        let delay = Duration::from_millis(250 * (u64::from(spi_u32(SPI_GETKEYBOARDDELAY)) + 1));
        // the setting is 0..=31, roughly 2.5..=30 repeats per second
        let rate = 2.5 + f64::from(spi_u32(SPI_GETKEYBOARDSPEED)) * (27.5 / 31.0);
        (delay, Duration::from_secs_f64(1.0 / rate))
    }

    fn input_ready(&self) -> Result<(), String> {
        if on_default_desktop() {
            Ok(())
        } else {
            Err("lock screen or UAC prompt".into())
        }
    }

    fn screen_locked(&self) -> bool {
        !on_default_desktop()
    }

    fn types_when_locked(&self) -> bool {
        false
    }

    fn processes(&self) -> Vec<String> {
        let mut names = Vec::new();
        // SAFETY: Toolhelp snapshot walk; the handle is closed.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap as isize == -1 {
                return names;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut entry);
            while ok != 0 {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
                ok = Process32NextW(snap, &mut entry);
            }
            CloseHandle(snap);
        }
        names
    }
}

fn spi_u32(action: u32) -> u32 {
    let mut v: u32 = 0;
    // SAFETY: both actions write one UINT.
    unsafe { SystemParametersInfoW(action, 0, (&mut v as *mut u32).cast(), 0) };
    v
}

/// The lock screen and UAC prompts are on a secure desktop that normal processes can't open.
fn on_default_desktop() -> bool {
    // SAFETY: the handle is checked and closed; the buffer size is in bytes.
    unsafe {
        let desk = OpenInputDesktop(0, 0, 0x0001 /* DESKTOP_READOBJECTS */);
        if desk.is_null() {
            return false;
        }
        let mut name = [0u16; 64];
        let mut needed = 0u32;
        let ok = GetUserObjectInformationW(
            desk,
            UOI_NAME,
            name.as_mut_ptr().cast(),
            std::mem::size_of_val(&name) as u32,
            &mut needed,
        );
        CloseDesktop(desk);
        let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        ok != 0 && String::from_utf16_lossy(&name[..len]).eq_ignore_ascii_case("default")
    }
}
