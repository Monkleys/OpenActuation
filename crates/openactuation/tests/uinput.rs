#![cfg(target_os = "linux")]

use openactuation_core::keys::{LEFT_SHIFT, S};
use openactuation_core::settings::MacModifiers;
use std::fs::File;
use std::io::Read;
use std::time::{Duration, Instant};

const NAME: &str = "openactuation virtual keyboard";

fn event_node() -> File {
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        let found = std::fs::read_dir("/sys/class/input")
            .expect("sysfs")
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
            .find(|e| {
                std::fs::read_to_string(e.path().join("device/name"))
                    .is_ok_and(|n| n.trim() == NAME)
            });
        if let Some(e) = found {
            return File::open(format!("/dev/input/{}", e.file_name().to_string_lossy()))
                .expect("open the event node");
        }
        assert!(
            Instant::now() < until,
            "the virtual keyboard never appeared"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// (type, code, value) of the next `n` events.
fn read_events(node: &mut File, n: usize) -> Vec<(u16, u16, i32)> {
    let mut buf = vec![0u8; 24 * n];
    node.read_exact(&mut buf).expect("read events");
    buf.as_chunks::<24>()
        .0
        .iter()
        .map(|e| {
            (
                u16::from_ne_bytes([e[16], e[17]]),
                u16::from_ne_bytes([e[18], e[19]]),
                i32::from_ne_bytes([e[20], e[21], e[22], e[23]]),
            )
        })
        .collect()
}

#[test]
#[ignore = "needs write access to /dev/uinput and read access to /dev/input"]
fn keys_arrive_as_kernel_input_events() {
    let mut platform = openactuation::platform::native();
    platform.input_ready().expect("virtual keyboard");
    let mut node = event_node();

    let m = MacModifiers::default();
    platform.send(LEFT_SHIFT, true, false, m);
    platform.send(S, true, false, m);
    platform.send(S, true, true, m);
    platform.send(S, false, false, m);
    platform.send(LEFT_SHIFT, false, false, m);

    let keys: Vec<_> = read_events(&mut node, 10)
        .into_iter()
        .filter(|&(kind, ..)| kind == 1)
        .map(|(_, code, value)| (code, value))
        .collect();
    assert_eq!(keys, [(42, 1), (31, 1), (31, 2), (31, 0), (42, 0)]);
}
