//! Physical layouts in key units (1u = one letter key).

use crate::keys::{self as k, KeyId};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LayoutKey {
    pub id: KeyId,
    /// Left edge and row.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Layout {
    pub name: &'static str,
    pub keys: Vec<LayoutKey>,
}

#[derive(Clone, Copy, Debug)]
pub enum Item {
    Key(KeyId),
    Wide(KeyId, f32),
    /// Numpad + and Enter.
    Tall(KeyId, f32, f32),
    Gap(f32),
}

impl Layout {
    pub fn from_rows(name: &'static str, rows: &[(f32, &[Item])]) -> Self {
        let mut keys = Vec::new();
        for &(y, items) in rows {
            let mut x = 0.0;
            for item in items {
                let (id, w, h) = match *item {
                    Item::Key(id) => (id, 1.0, 1.0),
                    Item::Wide(id, w) => (id, w, 1.0),
                    Item::Tall(id, w, h) => (id, w, h),
                    Item::Gap(g) => {
                        x += g;
                        continue;
                    }
                };
                keys.push(LayoutKey { id, x, y, w, h });
                x += w;
            }
        }
        Self { name, keys }
    }

    pub fn width(&self) -> f32 {
        self.keys.iter().map(|k| k.x + k.w).fold(0.0, f32::max)
    }

    pub fn height(&self) -> f32 {
        self.keys.iter().map(|k| k.y + k.h).fold(0.0, f32::max)
    }

    pub fn contains(&self, id: KeyId) -> bool {
        self.keys.iter().any(|k| k.id == id)
    }
}

/// 104 keys, with Fn in place of the right Win key.
pub fn ansi_full_size() -> Layout {
    use Item::{Gap, Key, Tall, Wide};
    Layout::from_rows(
        "ANSI full size",
        &[
            (
                0.0,
                &[
                    Key(k::ESC),
                    Gap(1.0),
                    Key(k::F1),
                    Key(k::F2),
                    Key(k::F3),
                    Key(k::F4),
                    Gap(0.5),
                    Key(k::F5),
                    Key(k::F6),
                    Key(k::F7),
                    Key(k::F8),
                    Gap(0.5),
                    Key(k::F9),
                    Key(k::F10),
                    Key(k::F11),
                    Key(k::F12),
                    Gap(0.25),
                    Key(k::PRINT_SCREEN),
                    Key(k::SCROLL_LOCK),
                    Key(k::PAUSE),
                ],
            ),
            (
                1.25,
                &[
                    Key(k::GRAVE),
                    Key(k::DIGIT_1),
                    Key(k::DIGIT_2),
                    Key(k::DIGIT_3),
                    Key(k::DIGIT_4),
                    Key(k::DIGIT_5),
                    Key(k::DIGIT_6),
                    Key(k::DIGIT_7),
                    Key(k::DIGIT_8),
                    Key(k::DIGIT_9),
                    Key(k::DIGIT_0),
                    Key(k::MINUS),
                    Key(k::EQUAL),
                    Wide(k::BACKSPACE, 2.0),
                    Gap(0.25),
                    Key(k::INSERT),
                    Key(k::HOME),
                    Key(k::PAGE_UP),
                    Gap(0.25),
                    Key(k::NUM_LOCK),
                    Key(k::NUMPAD_SLASH),
                    Key(k::NUMPAD_STAR),
                    Key(k::NUMPAD_MINUS),
                ],
            ),
            (
                2.25,
                &[
                    Wide(k::TAB, 1.5),
                    Key(k::Q),
                    Key(k::W),
                    Key(k::E),
                    Key(k::R),
                    Key(k::T),
                    Key(k::Y),
                    Key(k::U),
                    Key(k::I),
                    Key(k::O),
                    Key(k::P),
                    Key(k::LEFT_BRACKET),
                    Key(k::RIGHT_BRACKET),
                    Wide(k::BACKSLASH, 1.5),
                    Gap(0.25),
                    Key(k::DELETE),
                    Key(k::END),
                    Key(k::PAGE_DOWN),
                    Gap(0.25),
                    Key(k::NUMPAD_7),
                    Key(k::NUMPAD_8),
                    Key(k::NUMPAD_9),
                    Tall(k::NUMPAD_PLUS, 1.0, 2.0),
                ],
            ),
            (
                3.25,
                &[
                    Wide(k::CAPS_LOCK, 1.75),
                    Key(k::A),
                    Key(k::S),
                    Key(k::D),
                    Key(k::F),
                    Key(k::G),
                    Key(k::H),
                    Key(k::J),
                    Key(k::K),
                    Key(k::L),
                    Key(k::SEMICOLON),
                    Key(k::QUOTE),
                    Wide(k::ENTER, 2.25),
                    Gap(3.5),
                    Key(k::NUMPAD_4),
                    Key(k::NUMPAD_5),
                    Key(k::NUMPAD_6),
                ],
            ),
            (
                4.25,
                &[
                    Wide(k::LEFT_SHIFT, 2.25),
                    Key(k::Z),
                    Key(k::X),
                    Key(k::C),
                    Key(k::V),
                    Key(k::B),
                    Key(k::N),
                    Key(k::M),
                    Key(k::COMMA),
                    Key(k::PERIOD),
                    Key(k::SLASH),
                    Wide(k::RIGHT_SHIFT, 2.75),
                    Gap(1.25),
                    Key(k::UP),
                    Gap(1.25),
                    Key(k::NUMPAD_1),
                    Key(k::NUMPAD_2),
                    Key(k::NUMPAD_3),
                    Tall(k::NUMPAD_ENTER, 1.0, 2.0),
                ],
            ),
            (
                5.25,
                &[
                    Wide(k::LEFT_CTRL, 1.25),
                    Wide(k::LEFT_WIN, 1.25),
                    Wide(k::LEFT_ALT, 1.25),
                    Wide(k::SPACE, 6.25),
                    Wide(k::RIGHT_ALT, 1.25),
                    Wide(k::FN, 1.25),
                    Wide(k::MENU, 1.25),
                    Wide(k::RIGHT_CTRL, 1.25),
                    Gap(0.25),
                    Key(k::LEFT),
                    Key(k::DOWN),
                    Key(k::RIGHT),
                    Gap(0.25),
                    Wide(k::NUMPAD_0, 2.0),
                    Key(k::NUMPAD_PERIOD),
                ],
            ),
        ],
    )
}

/// 87 keys.
pub fn ansi_tkl() -> Layout {
    let mut layout = ansi_full_size();
    layout.name = "ANSI tenkeyless";
    layout.keys.retain(|k| k.x < 18.5);
    layout
}

/// 61 keys.
pub fn ansi_60() -> Layout {
    let mut layout = ansi_full_size();
    layout.name = "ANSI 60%";
    layout.keys.retain(|k| k.x < 15.0 && k.y >= 1.25);
    for k in &mut layout.keys {
        k.y -= 1.25;
    }
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_size_dimensions() {
        let l = ansi_full_size();
        assert_eq!(l.keys.len(), 104);
        assert_eq!(l.width(), 22.5);
        assert_eq!(l.height(), 6.25);
    }

    #[test]
    fn every_key_is_known_and_unique() {
        let l = ansi_full_size();
        let mut ids: Vec<_> = l.keys.iter().map(|k| k.id).collect();
        assert!(ids.iter().all(|id| id.info().is_some()));
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), l.keys.len());
    }

    #[test]
    fn smaller_layouts() {
        let tkl = ansi_tkl();
        assert_eq!(
            (tkl.keys.len(), tkl.width(), tkl.height()),
            (87, 18.25, 6.25)
        );
        let sixty = ansi_60();
        assert_eq!(
            (sixty.keys.len(), sixty.width(), sixty.height()),
            (61, 15.0, 5.0)
        );
        assert!(!sixty.contains(k::ESC) && sixty.contains(k::GRAVE));
    }

    #[test]
    fn rows_do_not_overflow() {
        // every row of the main block ends at 15u
        let l = ansi_full_size();
        for y in [1.25, 2.25, 3.25, 4.25, 5.25] {
            let end = l
                .keys
                .iter()
                .filter(|k| k.y == y && k.x < 15.0)
                .map(|k| k.x + k.w)
                .fold(0.0, f32::max);
            assert_eq!(end, 15.0, "row {y}");
        }
    }
}
