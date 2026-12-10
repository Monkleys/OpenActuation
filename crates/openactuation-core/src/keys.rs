//! Keys are identified by their USB HID usage (keyboard page). Drivers and the OS layers
//! translate to and from it. Keys without a usage (Fn) use ids from 0xF000.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyClass {
    Alphanumeric,
    Modifier,
    Function,
    Editing,
    Navigation,
    Numpad,
}

/// Keycap colour in a two-tone set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct KeyInfo {
    pub id: KeyId,
    /// "Left Shift"
    pub name: &'static str,
    /// "Shift"
    pub legend: &'static str,
    pub class: KeyClass,
    pub tone: Tone,
}

#[rustfmt::skip]
mod ids {
    use super::KeyId;
    pub const A: KeyId = KeyId(0x0004);
    pub const B: KeyId = KeyId(0x0005);
    pub const C: KeyId = KeyId(0x0006);
    pub const D: KeyId = KeyId(0x0007);
    pub const E: KeyId = KeyId(0x0008);
    pub const F: KeyId = KeyId(0x0009);
    pub const G: KeyId = KeyId(0x000A);
    pub const H: KeyId = KeyId(0x000B);
    pub const I: KeyId = KeyId(0x000C);
    pub const J: KeyId = KeyId(0x000D);
    pub const K: KeyId = KeyId(0x000E);
    pub const L: KeyId = KeyId(0x000F);
    pub const M: KeyId = KeyId(0x0010);
    pub const N: KeyId = KeyId(0x0011);
    pub const O: KeyId = KeyId(0x0012);
    pub const P: KeyId = KeyId(0x0013);
    pub const Q: KeyId = KeyId(0x0014);
    pub const R: KeyId = KeyId(0x0015);
    pub const S: KeyId = KeyId(0x0016);
    pub const T: KeyId = KeyId(0x0017);
    pub const U: KeyId = KeyId(0x0018);
    pub const V: KeyId = KeyId(0x0019);
    pub const W: KeyId = KeyId(0x001A);
    pub const X: KeyId = KeyId(0x001B);
    pub const Y: KeyId = KeyId(0x001C);
    pub const Z: KeyId = KeyId(0x001D);
    pub const DIGIT_1: KeyId = KeyId(0x001E);
    pub const DIGIT_2: KeyId = KeyId(0x001F);
    pub const DIGIT_3: KeyId = KeyId(0x0020);
    pub const DIGIT_4: KeyId = KeyId(0x0021);
    pub const DIGIT_5: KeyId = KeyId(0x0022);
    pub const DIGIT_6: KeyId = KeyId(0x0023);
    pub const DIGIT_7: KeyId = KeyId(0x0024);
    pub const DIGIT_8: KeyId = KeyId(0x0025);
    pub const DIGIT_9: KeyId = KeyId(0x0026);
    pub const DIGIT_0: KeyId = KeyId(0x0027);
    pub const ENTER: KeyId = KeyId(0x0028);
    pub const ESC: KeyId = KeyId(0x0029);
    pub const BACKSPACE: KeyId = KeyId(0x002A);
    pub const TAB: KeyId = KeyId(0x002B);
    pub const SPACE: KeyId = KeyId(0x002C);
    pub const MINUS: KeyId = KeyId(0x002D);
    pub const EQUAL: KeyId = KeyId(0x002E);
    pub const LEFT_BRACKET: KeyId = KeyId(0x002F);
    pub const RIGHT_BRACKET: KeyId = KeyId(0x0030);
    pub const BACKSLASH: KeyId = KeyId(0x0031);
    pub const ISO_HASH: KeyId = KeyId(0x0032);
    pub const SEMICOLON: KeyId = KeyId(0x0033);
    pub const QUOTE: KeyId = KeyId(0x0034);
    pub const GRAVE: KeyId = KeyId(0x0035);
    pub const COMMA: KeyId = KeyId(0x0036);
    pub const PERIOD: KeyId = KeyId(0x0037);
    pub const SLASH: KeyId = KeyId(0x0038);
    pub const CAPS_LOCK: KeyId = KeyId(0x0039);
    pub const F1: KeyId = KeyId(0x003A);
    pub const F2: KeyId = KeyId(0x003B);
    pub const F3: KeyId = KeyId(0x003C);
    pub const F4: KeyId = KeyId(0x003D);
    pub const F5: KeyId = KeyId(0x003E);
    pub const F6: KeyId = KeyId(0x003F);
    pub const F7: KeyId = KeyId(0x0040);
    pub const F8: KeyId = KeyId(0x0041);
    pub const F9: KeyId = KeyId(0x0042);
    pub const F10: KeyId = KeyId(0x0043);
    pub const F11: KeyId = KeyId(0x0044);
    pub const F12: KeyId = KeyId(0x0045);
    pub const PRINT_SCREEN: KeyId = KeyId(0x0046);
    pub const SCROLL_LOCK: KeyId = KeyId(0x0047);
    pub const PAUSE: KeyId = KeyId(0x0048);
    pub const INSERT: KeyId = KeyId(0x0049);
    pub const HOME: KeyId = KeyId(0x004A);
    pub const PAGE_UP: KeyId = KeyId(0x004B);
    pub const DELETE: KeyId = KeyId(0x004C);
    pub const END: KeyId = KeyId(0x004D);
    pub const PAGE_DOWN: KeyId = KeyId(0x004E);
    pub const RIGHT: KeyId = KeyId(0x004F);
    pub const LEFT: KeyId = KeyId(0x0050);
    pub const DOWN: KeyId = KeyId(0x0051);
    pub const UP: KeyId = KeyId(0x0052);
    pub const NUM_LOCK: KeyId = KeyId(0x0053);
    pub const NUMPAD_SLASH: KeyId = KeyId(0x0054);
    pub const NUMPAD_STAR: KeyId = KeyId(0x0055);
    pub const NUMPAD_MINUS: KeyId = KeyId(0x0056);
    pub const NUMPAD_PLUS: KeyId = KeyId(0x0057);
    pub const NUMPAD_ENTER: KeyId = KeyId(0x0058);
    pub const NUMPAD_1: KeyId = KeyId(0x0059);
    pub const NUMPAD_2: KeyId = KeyId(0x005A);
    pub const NUMPAD_3: KeyId = KeyId(0x005B);
    pub const NUMPAD_4: KeyId = KeyId(0x005C);
    pub const NUMPAD_5: KeyId = KeyId(0x005D);
    pub const NUMPAD_6: KeyId = KeyId(0x005E);
    pub const NUMPAD_7: KeyId = KeyId(0x005F);
    pub const NUMPAD_8: KeyId = KeyId(0x0060);
    pub const NUMPAD_9: KeyId = KeyId(0x0061);
    pub const NUMPAD_0: KeyId = KeyId(0x0062);
    pub const NUMPAD_PERIOD: KeyId = KeyId(0x0063);
    pub const ISO_BACKSLASH: KeyId = KeyId(0x0064);
    pub const MENU: KeyId = KeyId(0x0065);
    pub const LEFT_CTRL: KeyId = KeyId(0x00E0);
    pub const LEFT_SHIFT: KeyId = KeyId(0x00E1);
    pub const LEFT_ALT: KeyId = KeyId(0x00E2);
    pub const LEFT_WIN: KeyId = KeyId(0x00E3);
    pub const RIGHT_CTRL: KeyId = KeyId(0x00E4);
    pub const RIGHT_SHIFT: KeyId = KeyId(0x00E5);
    pub const RIGHT_ALT: KeyId = KeyId(0x00E6);
    pub const RIGHT_WIN: KeyId = KeyId(0x00E7);
    pub const FN: KeyId = KeyId(0xF001);
}
pub use ids::*;

const fn info(
    id: KeyId,
    name: &'static str,
    legend: &'static str,
    class: KeyClass,
    tone: Tone,
) -> KeyInfo {
    KeyInfo {
        id,
        name,
        legend,
        class,
        tone,
    }
}

use KeyClass::*;
use Tone::*;

/// Sorted by id.
#[rustfmt::skip]
pub static KEYS: &[KeyInfo] = &[
    info(A, "A", "A", Alphanumeric, Light),
    info(B, "B", "B", Alphanumeric, Light),
    info(C, "C", "C", Alphanumeric, Light),
    info(D, "D", "D", Alphanumeric, Light),
    info(E, "E", "E", Alphanumeric, Light),
    info(F, "F", "F", Alphanumeric, Light),
    info(G, "G", "G", Alphanumeric, Light),
    info(H, "H", "H", Alphanumeric, Light),
    info(I, "I", "I", Alphanumeric, Light),
    info(J, "J", "J", Alphanumeric, Light),
    info(K, "K", "K", Alphanumeric, Light),
    info(L, "L", "L", Alphanumeric, Light),
    info(M, "M", "M", Alphanumeric, Light),
    info(N, "N", "N", Alphanumeric, Light),
    info(O, "O", "O", Alphanumeric, Light),
    info(P, "P", "P", Alphanumeric, Light),
    info(Q, "Q", "Q", Alphanumeric, Light),
    info(R, "R", "R", Alphanumeric, Light),
    info(S, "S", "S", Alphanumeric, Light),
    info(T, "T", "T", Alphanumeric, Light),
    info(U, "U", "U", Alphanumeric, Light),
    info(V, "V", "V", Alphanumeric, Light),
    info(W, "W", "W", Alphanumeric, Light),
    info(X, "X", "X", Alphanumeric, Light),
    info(Y, "Y", "Y", Alphanumeric, Light),
    info(Z, "Z", "Z", Alphanumeric, Light),
    info(DIGIT_1, "1", "1", Alphanumeric, Light),
    info(DIGIT_2, "2", "2", Alphanumeric, Light),
    info(DIGIT_3, "3", "3", Alphanumeric, Light),
    info(DIGIT_4, "4", "4", Alphanumeric, Light),
    info(DIGIT_5, "5", "5", Alphanumeric, Light),
    info(DIGIT_6, "6", "6", Alphanumeric, Light),
    info(DIGIT_7, "7", "7", Alphanumeric, Light),
    info(DIGIT_8, "8", "8", Alphanumeric, Light),
    info(DIGIT_9, "9", "9", Alphanumeric, Light),
    info(DIGIT_0, "0", "0", Alphanumeric, Light),
    info(ENTER, "Enter", "Enter", Editing, Dark),
    info(ESC, "Esc", "Esc", Function, Dark),
    info(BACKSPACE, "Backspace", "←", Editing, Dark),
    info(TAB, "Tab", "Tab", Editing, Dark),
    info(SPACE, "Space", "", Alphanumeric, Light),
    info(MINUS, "-", "-", Alphanumeric, Light),
    info(EQUAL, "=", "=", Alphanumeric, Light),
    info(LEFT_BRACKET, "[", "[", Alphanumeric, Light),
    info(RIGHT_BRACKET, "]", "]", Alphanumeric, Light),
    info(BACKSLASH, "\\", "\\", Alphanumeric, Light),
    info(ISO_HASH, "ISO #", "#", Alphanumeric, Light),
    info(SEMICOLON, ";", ";", Alphanumeric, Light),
    info(QUOTE, "'", "'", Alphanumeric, Light),
    info(GRAVE, "`", "`", Alphanumeric, Light),
    info(COMMA, ",", ",", Alphanumeric, Light),
    info(PERIOD, ".", ".", Alphanumeric, Light),
    info(SLASH, "/", "/", Alphanumeric, Light),
    info(CAPS_LOCK, "Caps Lock", "Caps", Modifier, Dark),
    info(F1, "F1", "F1", Function, Dark),
    info(F2, "F2", "F2", Function, Dark),
    info(F3, "F3", "F3", Function, Dark),
    info(F4, "F4", "F4", Function, Dark),
    info(F5, "F5", "F5", Function, Dark),
    info(F6, "F6", "F6", Function, Dark),
    info(F7, "F7", "F7", Function, Dark),
    info(F8, "F8", "F8", Function, Dark),
    info(F9, "F9", "F9", Function, Dark),
    info(F10, "F10", "F10", Function, Dark),
    info(F11, "F11", "F11", Function, Dark),
    info(F12, "F12", "F12", Function, Dark),
    info(PRINT_SCREEN, "Print Screen", "Print", Function, Dark),
    info(SCROLL_LOCK, "Scroll Lock", "Scroll", Function, Dark),
    info(PAUSE, "Pause", "Pause", Function, Dark),
    info(INSERT, "Insert", "Insert", Navigation, Dark),
    info(HOME, "Home", "Home", Navigation, Dark),
    info(PAGE_UP, "Page Up", "Pg Up", Navigation, Dark),
    info(DELETE, "Delete", "Delete", Navigation, Dark),
    info(END, "End", "End", Navigation, Dark),
    info(PAGE_DOWN, "Page Down", "Pg Dn", Navigation, Dark),
    info(RIGHT, "Right", "→", Navigation, Dark),
    info(LEFT, "Left", "←", Navigation, Dark),
    info(DOWN, "Down", "↓", Navigation, Dark),
    info(UP, "Up", "↑", Navigation, Dark),
    info(NUM_LOCK, "Num Lock", "Num", Numpad, Dark),
    info(NUMPAD_SLASH, "Numpad /", "/", Numpad, Dark),
    info(NUMPAD_STAR, "Numpad *", "*", Numpad, Dark),
    info(NUMPAD_MINUS, "Numpad -", "-", Numpad, Dark),
    info(NUMPAD_PLUS, "Numpad +", "+", Numpad, Dark),
    info(NUMPAD_ENTER, "Numpad Enter", "Enter", Numpad, Dark),
    info(NUMPAD_1, "Numpad 1", "1", Numpad, Light),
    info(NUMPAD_2, "Numpad 2", "2", Numpad, Light),
    info(NUMPAD_3, "Numpad 3", "3", Numpad, Light),
    info(NUMPAD_4, "Numpad 4", "4", Numpad, Light),
    info(NUMPAD_5, "Numpad 5", "5", Numpad, Light),
    info(NUMPAD_6, "Numpad 6", "6", Numpad, Light),
    info(NUMPAD_7, "Numpad 7", "7", Numpad, Light),
    info(NUMPAD_8, "Numpad 8", "8", Numpad, Light),
    info(NUMPAD_9, "Numpad 9", "9", Numpad, Light),
    info(NUMPAD_0, "Numpad 0", "0", Numpad, Light),
    info(NUMPAD_PERIOD, "Numpad .", ".", Numpad, Light),
    info(ISO_BACKSLASH, "ISO \\", "\\", Alphanumeric, Light),
    info(MENU, "Menu", "Menu", Editing, Dark),
    info(LEFT_CTRL, "Left Ctrl", "Ctrl", Modifier, Dark),
    info(LEFT_SHIFT, "Left Shift", "Shift", Modifier, Dark),
    info(LEFT_ALT, "Left Alt", "Alt", Modifier, Dark),
    info(LEFT_WIN, "Left Win", "Win", Modifier, Dark),
    info(RIGHT_CTRL, "Right Ctrl", "Ctrl", Modifier, Dark),
    info(RIGHT_SHIFT, "Right Shift", "Shift", Modifier, Dark),
    info(RIGHT_ALT, "Right Alt", "Alt", Modifier, Dark),
    info(RIGHT_WIN, "Right Win", "Win", Modifier, Dark),
    info(FN, "Fn", "Fn", Modifier, Dark),
];

impl KeyId {
    pub fn info(self) -> Option<&'static KeyInfo> {
        KEYS.binary_search_by_key(&self, |k| k.id)
            .ok()
            .map(|i| &KEYS[i])
    }

    pub fn is_modifier(self) -> bool {
        self.info().is_some_and(|k| k.class == KeyClass::Modifier)
    }

    pub fn name(self) -> String {
        self.info()
            .map(|k| k.name.to_string())
            .unwrap_or_else(|| format!("key 0x{:04X}", self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted_and_unique() {
        assert!(KEYS.windows(2).all(|w| w[0].id < w[1].id));
    }

    #[test]
    fn lookups() {
        assert_eq!(S.info().unwrap().name, "S");
        assert_eq!(S.0, 0x16);
        assert!(LEFT_SHIFT.is_modifier());
        assert!(FN.is_modifier());
        assert!(!SPACE.is_modifier());
        assert_eq!(LEFT_SHIFT.info().unwrap().legend, "Shift");
        assert_eq!(KeyId(0x9999).info().map(|k| k.name), None);
    }

    #[test]
    fn two_tone() {
        assert_eq!(A.info().unwrap().tone, Tone::Light);
        assert_eq!(NUMPAD_7.info().unwrap().tone, Tone::Light);
        assert_eq!(ESC.info().unwrap().tone, Tone::Dark);
        assert_eq!(NUMPAD_PLUS.info().unwrap().tone, Tone::Dark);
    }
}
