//! In its own test binary because the panic hook is global to the process.

mod common;

use common::{Harness, Step};
use openactuation::app;
use openactuation_core::keys::S;
use openactuation_core::settings::Settings;
use std::sync::atomic::Ordering;

#[test]
fn a_panic_outside_the_engine_hands_typing_back() {
    let mut h = Harness::start(1, Settings::default());
    app::install_panic_hook(h.shared.clone());
    h.wait_for_event("take_over");
    h.push(0, Step::Report(vec![(S, 255)]));
    h.wait_for_event("S down");

    // stands in for the window thread: the hook stops the engine before this thread unwinds
    let window = std::thread::spawn(|| panic!("window crashed"));
    assert!(window.join().is_err());

    assert!(h.shared.handed_back.load(Ordering::SeqCst));
    assert_eq!(h.events(), ["take_over", "S down", "S up", "hand_back"]);
    assert!(h.stop());
}
