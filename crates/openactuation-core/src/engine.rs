//! Turns depth reports into key presses.

use crate::device::Depths;
use crate::keys::KeyId;
use crate::settings::DeviceSettings;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: KeyId,
    pub down: bool,
    pub repeat: bool,
}

pub struct Engine {
    held: BTreeMap<KeyId, Instant>,
    repeat_key: Option<KeyId>,
    next_repeat: Instant,
    pub repeat_delay: Duration,
    pub repeat_interval: Duration,
}

impl Engine {
    pub fn new(repeat_delay: Duration, repeat_interval: Duration) -> Self {
        Self {
            held: BTreeMap::new(),
            repeat_key: None,
            next_repeat: Instant::now(),
            repeat_delay,
            repeat_interval,
        }
    }

    pub fn held(&self) -> impl Iterator<Item = KeyId> + '_ {
        self.held.keys().copied()
    }

    pub fn is_idle(&self) -> bool {
        self.held.is_empty()
    }

    /// Releases come before presses, so a fast roll never briefly swaps two keys.
    pub fn update(
        &mut self,
        depths: &Depths,
        settings: &DeviceSettings,
        now: Instant,
        out: &mut Vec<KeyEvent>,
    ) {
        let released: Vec<KeyId> = self
            .held
            .keys()
            .copied()
            .filter(|&pos| {
                depths.get(&pos).copied().unwrap_or(0) < settings.thresholds(pos).release
            })
            .collect();
        for pos in released {
            self.held.remove(&pos);
            if self.repeat_key == Some(pos) {
                self.repeat_key = None;
            }
            out.push(KeyEvent {
                key: pos,
                down: false,
                repeat: false,
            });
        }
        for (&pos, &depth) in depths {
            if self.held.contains_key(&pos) || depth < settings.thresholds(pos).press {
                continue;
            }
            if pos.info().is_none() {
                continue;
            }
            self.held.insert(pos, now);
            out.push(KeyEvent {
                key: pos,
                down: true,
                repeat: false,
            });
            if !pos.is_modifier() {
                self.repeat_key = Some(pos);
                self.next_repeat = now + self.repeat_delay;
            }
        }
    }

    /// Call every few ms; typed keys don't auto-repeat.
    pub fn tick(&mut self, now: Instant) -> Option<KeyEvent> {
        let pos = self.repeat_key?;
        if now < self.next_repeat {
            return None;
        }
        self.next_repeat = now + self.repeat_interval;
        Some(KeyEvent {
            key: pos,
            down: true,
            repeat: true,
        })
    }

    pub fn release_all(&mut self, out: &mut Vec<KeyEvent>) {
        for pos in std::mem::take(&mut self.held).into_keys() {
            out.push(KeyEvent {
                key: pos,
                down: false,
                repeat: false,
            });
        }
        self.repeat_key = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::keys::{LEFT_SHIFT as SHIFT, S};

    fn depths(pairs: &[(KeyId, u8)]) -> Depths {
        pairs.iter().copied().collect()
    }

    fn run(e: &mut Engine, d: &[(KeyId, u8)], now: Instant) -> Vec<KeyEvent> {
        let mut out = Vec::new();
        e.update(&depths(d), &DeviceSettings::default(), now, &mut out);
        out
    }

    fn engine() -> Engine {
        Engine::new(Duration::from_millis(500), Duration::from_millis(33))
    }

    #[test]
    fn press_and_release_with_hysteresis() {
        let mut e = engine();
        let t = Instant::now();
        assert!(run(&mut e, &[(S, 183)], t).is_empty());
        assert_eq!(
            run(&mut e, &[(S, 184)], t),
            vec![KeyEvent {
                key: S,
                down: true,
                repeat: false
            }]
        );
        // between release (163) and press (184): stays down, no new events
        assert!(run(&mut e, &[(S, 170)], t).is_empty());
        assert!(run(&mut e, &[(S, 190)], t).is_empty());
        assert_eq!(
            run(&mut e, &[(S, 162)], t),
            vec![KeyEvent {
                key: S,
                down: false,
                repeat: false
            }]
        );
    }

    #[test]
    fn missing_key_means_released() {
        let mut e = engine();
        let t = Instant::now();
        run(&mut e, &[(S, 255)], t);
        assert_eq!(
            run(&mut e, &[], t),
            vec![KeyEvent {
                key: S,
                down: false,
                repeat: false
            }]
        );
    }

    #[test]
    fn repeats_after_delay_then_at_interval() {
        let mut e = engine();
        let t = Instant::now();
        run(&mut e, &[(S, 255)], t);
        assert_eq!(e.tick(t + Duration::from_millis(499)), None);
        assert!(e.tick(t + Duration::from_millis(500)).unwrap().repeat);
        assert_eq!(e.tick(t + Duration::from_millis(510)), None);
        assert!(e.tick(t + Duration::from_millis(534)).is_some());
    }

    #[test]
    fn no_repeat_after_release() {
        let mut e = engine();
        let t = Instant::now();
        run(&mut e, &[(S, 255)], t);
        run(&mut e, &[], t + Duration::from_millis(100));
        assert_eq!(e.tick(t + Duration::from_secs(2)), None);
    }

    #[test]
    fn modifiers_do_not_repeat_and_do_not_stop_repeat() {
        let mut e = engine();
        let t = Instant::now();
        run(&mut e, &[(S, 255)], t);
        run(
            &mut e,
            &[(S, 255), (SHIFT, 255)],
            t + Duration::from_millis(100),
        );
        assert_eq!(
            e.tick(t + Duration::from_millis(500)).map(|k| k.key),
            Some(S)
        );
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let mut e = engine();
        assert!(run(&mut e, &[(KeyId(0x9999), 255)], Instant::now()).is_empty());
    }

    #[test]
    fn release_all() {
        let mut e = engine();
        let t = Instant::now();
        run(&mut e, &[(S, 255), (SHIFT, 255)], t);
        let mut out = Vec::new();
        e.release_all(&mut out);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|k| !k.down));
        assert!(e.is_idle());
        assert_eq!(e.tick(t + Duration::from_secs(1)), None);
    }
}
