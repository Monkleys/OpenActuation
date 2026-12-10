mod common;

use common::{DEVICE_ID, FAST, Harness, Step, index};
use openactuation::app::Timing;
use openactuation_core::keys::S;
use openactuation_core::settings::{DeviceSettings, Settings};
use std::sync::atomic::Ordering;
use std::time::Duration;

#[test]
fn types_a_key_past_actuation_and_hands_back_on_quit() {
    let mut h = Harness::start(1, Settings::default());
    h.wait_for_event("take_over");
    h.push(0, Step::Report(vec![(S, 120)])); // below the default 2.6 mm (184)
    h.push(0, Step::Report(vec![(S, 200)]));
    h.push(0, Step::Report(vec![]));
    h.wait_for_event("S up");
    assert!(h.stop());
    assert_eq!(h.events(), ["take_over", "S down", "S up", "hand_back"]);
    assert!(h.shared.handed_back.load(Ordering::SeqCst));
}

#[test]
fn waits_while_no_keyboard_is_connected() {
    let mut h = Harness::start(0, Settings::default());
    h.wait("status", |_| h.status() == "waiting for keyboard");
    assert!(h.stop());
    assert!(h.events().is_empty());
}

#[test]
fn does_not_take_over_while_the_vendor_app_runs() {
    // Set before the engine starts; setting it afterwards races the first take-over.
    let mut h = Harness::start_with_vendor_running(1, Settings::default());
    h.wait("pause", |_| h.status() == "paused: Fake Vendor is running");
    assert!(!h.events().contains(&"take_over".to_string()));
    h.vendor_running.store(false, Ordering::SeqCst);
    h.wait_for_event("take_over");
    assert!(h.stop());
}

#[test]
fn vendor_app_starting_releases_held_keys_and_hands_back() {
    let mut h = Harness::start(1, Settings::default());
    h.wait_for_event("take_over");
    h.push(0, Step::Report(vec![(S, 255)]));
    h.wait_for_event("S down");
    h.vendor_running.store(true, Ordering::SeqCst);
    h.wait_for_event("hand_back");
    let e = h.events();
    assert!(index(&e, "S up") < index(&e, "hand_back"));
    assert!(h.stop());
}

#[test]
fn lock_screen_hands_back_where_typing_is_not_accepted() {
    let mut h = Harness::start(1, Settings::default());
    h.wait_for_event("take_over");
    h.locked.store(true, Ordering::SeqCst);
    h.wait_for_event("hand_back");
    assert_eq!(h.status(), "paused: screen is locked");
    assert!(h.stop());
}

#[test]
fn reconnects_after_the_keyboard_is_unplugged() {
    let mut h = Harness::start(2, Settings::default());
    h.wait_for_event("take_over");
    h.push(0, Step::Report(vec![(S, 255)]));
    h.wait_for_event("S down");
    h.push(0, Step::Disconnect);
    h.wait("second take-over", |e| {
        e.iter().filter(|x| *x == "take_over").count() == 2
    });
    let e = h.events();
    assert!(index(&e, "S up") < e.iter().rposition(|x| x == "take_over").unwrap());
    // an unplugged keyboard resets itself; nothing to hand back
    assert!(!e.contains(&"hand_back".to_string()));
    h.wait("active", |_| h.status() == "active");
    assert!(h.stop());
}

#[test]
fn sends_keep_alive_while_idle() {
    let timing = Timing {
        keep_alive_every: Duration::from_millis(20),
        ..FAST
    };
    let mut h = Harness::start_with(1, Settings::default(), timing);
    h.wait_for_event("keep_alive");
    assert!(h.stop());
}

#[test]
fn uses_the_keyboards_own_settings() {
    let mut settings = Settings::default();
    settings.set_device(
        DEVICE_ID,
        DeviceSettings {
            actuation_mm: 1.0,
            ..Default::default()
        },
    );
    let mut h = Harness::start(1, settings);
    h.wait_for_event("take_over");
    h.push(0, Step::Report(vec![(S, 80)])); // past 1.0 mm (71), short of the default 2.6 mm
    h.wait_for_event("S down");
    assert!(h.stop());
}

#[test]
fn hands_back_when_the_engine_panics() {
    let mut h = Harness::start(1, Settings::default());
    h.wait_for_event("take_over");
    h.push(0, Step::Report(vec![(S, 255)]));
    h.wait_for_event("S down");
    h.push(0, Step::Panic);
    assert!(!h.stop(), "the engine thread should have panicked");
    let e = h.events();
    assert!(index(&e, "S up") < index(&e, "hand_back"));
    assert!(h.shared.handed_back.load(Ordering::SeqCst));
}
