//! Needs Input Monitoring (to read the keyboard) and Accessibility (to type). Without both
//! `input_ready` fails, so the keyboard is never taken over.

use super::Platform;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, EventField};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use openactuation_core::keys::{self, KeyId};
use openactuation_core::settings::MacModifiers;
use std::collections::BTreeSet;
use std::ffi::{c_char, c_void};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const CAPS: u16 = 0x39;
const ARROWS: [u16; 4] = [0x7B, 0x7C, 0x7D, 0x7E];
const FN_KEYS: [u16; 21] = [
    0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, 0x69, 0x6B, 0x71, 0x72,
    0x73, 0x74, 0x75, 0x77, 0x79,
];
const KEYPAD: [u16; 17] = [
    0x41, 0x43, 0x45, 0x47, 0x4B, 0x4C, 0x4E, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5B,
    0x5C,
];

const F_BASE: u64 = 0x100;
const F_CAPS: u64 = 0x10000;
const F_NUMPAD: u64 = 0x20_0000;
const F_FN: u64 = 0x80_0000;

/// Event flags for a modifier: generic mask | left/right device bit.
fn modifier_flags(vk: u16) -> Option<u64> {
    Some(match vk {
        0x38 => 0x20000 | 0x02,   // left shift
        0x3C => 0x20000 | 0x04,   // right shift
        0x3B => 0x40000 | 0x01,   // left control
        0x3E => 0x40000 | 0x2000, // right control
        0x3A => 0x80000 | 0x20,   // left option
        0x3D => 0x80000 | 0x40,   // right option
        0x37 => 0x100000 | 0x08,  // left command
        0x36 => 0x100000 | 0x10,  // right command
        _ => return None,
    })
}

/// kVK_* codes. PC-only keys: Print Screen / Scroll Lock / Pause = F13 / F14 / F15,
/// Insert = Help, Num Lock = Clear.
fn mac_key(key: KeyId) -> Option<u16> {
    use keys::*;
    #[rustfmt::skip]
    let k = match key {
        A => 0x00,
        B => 0x0B,
        C => 0x08,
        D => 0x02,
        E => 0x0E,
        F => 0x03,
        G => 0x05,
        H => 0x04,
        I => 0x22,
        J => 0x26,
        K => 0x28,
        L => 0x25,
        M => 0x2E,
        N => 0x2D,
        O => 0x1F,
        P => 0x23,
        Q => 0x0C,
        R => 0x0F,
        S => 0x01,
        T => 0x11,
        U => 0x20,
        V => 0x09,
        W => 0x0D,
        X => 0x07,
        Y => 0x10,
        Z => 0x06,
        DIGIT_1 => 0x12,
        DIGIT_2 => 0x13,
        DIGIT_3 => 0x14,
        DIGIT_4 => 0x15,
        DIGIT_5 => 0x17,
        DIGIT_6 => 0x16,
        DIGIT_7 => 0x1A,
        DIGIT_8 => 0x1C,
        DIGIT_9 => 0x19,
        DIGIT_0 => 0x1D,
        ENTER => 0x24,
        ESC => 0x35,
        BACKSPACE => 0x33,
        TAB => 0x30,
        SPACE => 0x31,
        MINUS => 0x1B,
        EQUAL => 0x18,
        LEFT_BRACKET => 0x21,
        RIGHT_BRACKET => 0x1E,
        BACKSLASH => 0x2A,
        ISO_HASH => 0x2A,
        SEMICOLON => 0x29,
        QUOTE => 0x27,
        GRAVE => 0x32,
        COMMA => 0x2B,
        PERIOD => 0x2F,
        SLASH => 0x2C,
        CAPS_LOCK => 0x39,
        F1 => 0x7A,
        F2 => 0x78,
        F3 => 0x63,
        F4 => 0x76,
        F5 => 0x60,
        F6 => 0x61,
        F7 => 0x62,
        F8 => 0x64,
        F9 => 0x65,
        F10 => 0x6D,
        F11 => 0x67,
        F12 => 0x6F,
        PRINT_SCREEN => 0x69,
        SCROLL_LOCK => 0x6B,
        PAUSE => 0x71,
        INSERT => 0x72,
        HOME => 0x73,
        PAGE_UP => 0x74,
        DELETE => 0x75,
        END => 0x77,
        PAGE_DOWN => 0x79,
        RIGHT => 0x7C,
        LEFT => 0x7B,
        DOWN => 0x7D,
        UP => 0x7E,
        NUM_LOCK => 0x47,
        NUMPAD_SLASH => 0x4B,
        NUMPAD_STAR => 0x43,
        NUMPAD_MINUS => 0x4E,
        NUMPAD_PLUS => 0x45,
        NUMPAD_ENTER => 0x4C,
        NUMPAD_1 => 0x53,
        NUMPAD_2 => 0x54,
        NUMPAD_3 => 0x55,
        NUMPAD_4 => 0x56,
        NUMPAD_5 => 0x57,
        NUMPAD_6 => 0x58,
        NUMPAD_7 => 0x59,
        NUMPAD_8 => 0x5B,
        NUMPAD_9 => 0x5C,
        NUMPAD_0 => 0x52,
        NUMPAD_PERIOD => 0x41,
        ISO_BACKSLASH => 0x0A,
        MENU => 0x6E,
        LEFT_CTRL => 0x3B,
        LEFT_SHIFT => 0x38,
        LEFT_ALT => 0x3A,
        LEFT_WIN => 0x37,
        RIGHT_CTRL => 0x3E,
        RIGHT_SHIFT => 0x3C,
        RIGHT_ALT => 0x3D,
        RIGHT_WIN => 0x36,
        _ => return None,
    };
    Some(k)
}

/// macOS applies its Modifier Keys setting to hardware events only, so it's done here.
fn keycode(key: KeyId, layout: MacModifiers) -> Option<u16> {
    if layout == MacModifiers::CtrlIsCommand {
        match key {
            keys::LEFT_CTRL => return Some(0x37),  // Command
            keys::RIGHT_CTRL => return Some(0x36), // Right Command
            keys::LEFT_WIN => return Some(0x3B),   // Control
            keys::RIGHT_WIN => return Some(0x3E),  // Right Control
            _ => {}
        }
    }
    mac_key(key)
}

pub struct MacOs {
    source: Option<CGEventSource>,
    mods: BTreeSet<u16>,
    caps: bool,
}

impl Default for MacOs {
    fn default() -> Self {
        Self {
            source: CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok(),
            mods: BTreeSet::new(),
            caps: false,
        }
    }
}

impl MacOs {
    fn flags(&self, vk: u16) -> u64 {
        let mut f = F_BASE | if self.caps { F_CAPS } else { 0 };
        for m in &self.mods {
            f |= modifier_flags(*m).unwrap_or(0);
        }
        if ARROWS.contains(&vk) {
            f |= F_NUMPAD | F_FN;
        } else if FN_KEYS.contains(&vk) {
            f |= F_FN;
        } else if KEYPAD.contains(&vk) {
            f |= F_NUMPAD;
        }
        f
    }

    fn post(&mut self, key: KeyId, down: bool, repeat: bool, modifiers: MacModifiers) {
        let Some(vk) = keycode(key, modifiers) else {
            return;
        };
        if vk == CAPS {
            // a typed caps lock event doesn't change the lock state, so set it directly
            if down && !repeat {
                self.caps = toggle_caps_lock(self.caps);
            }
            return;
        }
        let is_mod = modifier_flags(vk).is_some();
        if is_mod {
            if down {
                self.mods.insert(vk);
            } else {
                self.mods.remove(&vk);
            }
        }
        let Some(source) = self.source.clone() else {
            return;
        };
        let Ok(event) = CGEvent::new_keyboard_event(source, vk, down) else {
            log::debug!("could not create key event for {}", key.name());
            return;
        };
        if is_mod {
            event.set_type(CGEventType::FlagsChanged);
        }
        if repeat {
            event.set_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT, 1);
        }
        event.set_flags(CGEventFlags::from_bits_retain(self.flags(vk)));
        event.post(CGEventTapLocation::HID);
    }
}

type IoObject = u32;
const KIO_MAIN_PORT_DEFAULT: u32 = 0;
const KIO_HID_PARAM_CONNECT_TYPE: u32 = 1;
const KIO_HID_CAPS_LOCK_STATE: i32 = 1;
const KIO_HID_REQUEST_TYPE_LISTEN_EVENT: u32 = 1;
const KIO_HID_ACCESS_TYPE_GRANTED: u32 = 0;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(main_port: u32, matching: *mut c_void) -> IoObject;
    fn IOServiceOpen(service: IoObject, task: u32, kind: u32, connect: *mut IoObject) -> i32;
    fn IOObjectRelease(object: IoObject) -> i32;
    fn IOHIDGetModifierLockState(connect: IoObject, selector: i32, state: *mut bool) -> i32;
    fn IOHIDSetModifierLockState(connect: IoObject, selector: i32, state: bool) -> i32;
    fn IOHIDCheckAccess(request: u32) -> u32;
    fn IOHIDRequestAccess(request: u32) -> bool;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

unsafe extern "C" {
    static mach_task_self_: u32;
}

fn toggle_caps_lock(current: bool) -> bool {
    // SAFETY: IOKit calls with checked return codes; the service and connection are released
    // by the kernel when the process exits, and the connection is reused only within this call.
    unsafe {
        let svc = IOServiceGetMatchingService(
            KIO_MAIN_PORT_DEFAULT,
            IOServiceMatching(c"IOHIDSystem".as_ptr()),
        );
        if svc == 0 {
            return !current;
        }
        let mut conn: IoObject = 0;
        let opened =
            IOServiceOpen(svc, mach_task_self_, KIO_HID_PARAM_CONNECT_TYPE, &mut conn) == 0;
        IOObjectRelease(svc);
        if !opened {
            return !current;
        }
        let mut state = false;
        let next = if IOHIDGetModifierLockState(conn, KIO_HID_CAPS_LOCK_STATE, &mut state) == 0 {
            let next = !state;
            IOHIDSetModifierLockState(conn, KIO_HID_CAPS_LOCK_STATE, next);
            next
        } else {
            !current
        };
        IOObjectRelease(conn);
        next
    }
}

fn session_flag(name: &'static str) -> Option<bool> {
    // SAFETY: CGSessionCopyCurrentDictionary follows the create rule; the wrapper releases it.
    let dict = unsafe {
        let raw = CGSessionCopyCurrentDictionary();
        if raw.is_null() {
            return None;
        }
        CFDictionary::<CFString, CFType>::wrap_under_create_rule(raw)
    };
    let value = dict.find(CFString::from_static_string(name))?;
    value.downcast::<CFBoolean>().map(bool::from)
}

static ASKED_POST: AtomicBool = AtomicBool::new(false);
static ASKED_LISTEN: AtomicBool = AtomicBool::new(false);

fn input_ready() -> Result<(), String> {
    // SAFETY: C calls without pointer arguments.
    unsafe {
        if session_flag("kCGSSessionOnConsoleKey") == Some(false) {
            return Err("another user is on screen".into());
        }
        if !(CGPreflightPostEventAccess() || AXIsProcessTrusted()) {
            if !ASKED_POST.swap(true, Ordering::Relaxed) {
                CGRequestPostEventAccess();
            }
            return Err(
                "needs Accessibility permission (System Settings > Privacy & Security)".into(),
            );
        }
        if IOHIDCheckAccess(KIO_HID_REQUEST_TYPE_LISTEN_EVENT) != KIO_HID_ACCESS_TYPE_GRANTED {
            if !ASKED_LISTEN.swap(true, Ordering::Relaxed) {
                IOHIDRequestAccess(KIO_HID_REQUEST_TYPE_LISTEN_EVENT);
            }
            return Err(
                "needs Input Monitoring permission (System Settings > Privacy & Security)".into(),
            );
        }
    }
    Ok(())
}

fn global_default(key: &str, fallback: u64) -> u64 {
    Command::new("/usr/bin/defaults")
        .args(["read", "-g", key])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        .unwrap_or(fallback)
}

impl Platform for MacOs {
    fn send(&mut self, key: KeyId, down: bool, repeat: bool, modifiers: MacModifiers) {
        self.post(key, down, repeat, modifiers);
    }

    fn repeat_timing(&self) -> (Duration, Duration) {
        // both settings are in 15 ms units
        (
            Duration::from_millis(global_default("InitialKeyRepeat", 25) * 15),
            Duration::from_millis(global_default("KeyRepeat", 6).max(1) * 15),
        )
    }

    fn input_ready(&self) -> Result<(), String> {
        input_ready()
    }

    fn screen_locked(&self) -> bool {
        session_flag("CGSSessionScreenIsLocked").unwrap_or(false)
    }

    fn types_when_locked(&self) -> bool {
        true
    }

    /// Executable paths, from libproc: this runs every second, and starting `ps` each time
    /// would cost far more.
    fn processes(&self) -> Vec<String> {
        // SAFETY: the buffers are sized as passed; the counts the calls return are checked.
        unsafe {
            let n = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if n <= 0 {
                return Vec::new();
            }
            // room for processes started between the two calls
            let mut pids: Vec<libc::pid_t> = vec![0; n as usize + 64];
            let n = libc::proc_listallpids(
                pids.as_mut_ptr().cast(),
                (pids.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int,
            );
            if n <= 0 {
                return Vec::new();
            }
            pids.truncate(n as usize);
            let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
            pids.into_iter()
                .filter_map(|pid| {
                    let len = libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32);
                    (len > 0).then(|| String::from_utf8_lossy(&path[..len as usize]).into_owned())
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_running_programs_by_path() {
        let me = std::env::current_exe().unwrap().canonicalize().unwrap();
        let processes = MacOs::default().processes();
        assert!(processes.len() > 1);
        assert!(
            processes
                .iter()
                .any(|p| std::path::Path::new(p).canonicalize().ok().as_ref() == Some(&me)),
            "{me:?} not in {processes:?}"
        );
    }
}
