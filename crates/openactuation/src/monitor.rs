//! `openactuation monitor`: prints how deep each key went.

use anyhow::Result;
use openactuation_core::device::{Depths, Device};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Hands typing back when dropped, so the keyboard types again however `run` ends: an error,
/// a panic, or Ctrl+C.
struct TakenOver {
    device: Box<dyn Device>,
    handed_back: bool,
}

impl TakenOver {
    fn new(mut device: Box<dyn Device>) -> Result<Self> {
        device.take_over()?;
        Ok(Self {
            device,
            handed_back: false,
        })
    }

    fn hand_back(mut self) -> Result<()> {
        self.handed_back = true;
        self.device.hand_back()?;
        Ok(())
    }
}

impl Drop for TakenOver {
    fn drop(&mut self) {
        if !self.handed_back
            && let Err(e) = self.device.hand_back()
        {
            log::warn!("cannot hand typing back to the keyboard: {e}");
        }
    }
}

/// Runs for `duration` or until `stop` is set.
pub fn run(
    device: Box<dyn Device>,
    duration: Duration,
    stop: &AtomicBool,
    out: &mut dyn Write,
) -> Result<()> {
    let travel = device.info().full_travel_mm;
    let name = device.info().name;
    let mut kb = TakenOver::new(device)?;
    writeln!(
        out,
        "{name}: the keyboard won't type for {} s. Press the keys you want to check.",
        duration.as_secs()
    )?;
    writeln!(out, "{:<14} {:>8} {:>6}", "key", "peak", "of 255")?;
    let mut peaks = Depths::new();
    let until = Instant::now() + duration;
    while Instant::now() < until && !stop.load(Ordering::SeqCst) {
        let mut next = kb.device.read(2)?;
        while let Some(depths) = next {
            for (&key, &depth) in &depths {
                let p = peaks.entry(key).or_insert(0);
                *p = (*p).max(depth);
            }
            let released: Vec<_> = peaks
                .keys()
                .copied()
                .filter(|k| !depths.contains_key(k))
                .collect();
            for key in released {
                let peak = peaks.remove(&key).unwrap_or(0);
                let note = if peak == 255 { "  (sensor limit)" } else { "" };
                writeln!(
                    out,
                    "{:<14} {:>6.2}mm {peak:>6}{note}",
                    key.name(),
                    f64::from(peak) / 255.0 * travel
                )?;
            }
            next = kb.device.read(0)?;
        }
    }
    kb.hand_back()?;
    writeln!(out, "Done; the keyboard types normally again.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openactuation_core::device::DeviceInfo;
    use openactuation_core::error::Error;
    use openactuation_core::keys::{KeyId, S};
    use openactuation_core::layout;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    enum Step {
        Report(Vec<(KeyId, u8)>),
        Fail,
        Panic,
        /// Sets the stop flag, as Ctrl+C would.
        Stop(Arc<AtomicBool>),
    }

    struct Fake {
        info: DeviceInfo,
        steps: VecDeque<Step>,
        log: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Device for Fake {
        fn info(&self) -> &DeviceInfo {
            &self.info
        }
        fn take_over(&mut self) -> openactuation_core::Result<()> {
            self.log.lock().unwrap().push("take_over");
            Ok(())
        }
        fn hand_back(&mut self) -> openactuation_core::Result<()> {
            self.log.lock().unwrap().push("hand_back");
            Ok(())
        }
        fn read(&mut self, _: i32) -> openactuation_core::Result<Option<Depths>> {
            match self.steps.pop_front() {
                Some(Step::Report(keys)) => Ok(Some(keys.into_iter().collect())),
                Some(Step::Fail) => Err(Error::Disconnected("unplugged".into())),
                Some(Step::Panic) => panic!("scripted panic"),
                Some(Step::Stop(flag)) => {
                    flag.store(true, Ordering::SeqCst);
                    Ok(None)
                }
                None => Ok(None),
            }
        }
    }

    fn fake(steps: Vec<Step>) -> (Box<dyn Device>, Arc<Mutex<Vec<&'static str>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let device = Fake {
            info: DeviceInfo {
                id: "fake",
                name: "Fake",
                vendor_id: 1,
                product_id: 2,
                layout: layout::ansi_full_size(),
                full_travel_mm: 3.6,
                vendor_apps: &[],
            },
            steps: steps.into(),
            log: log.clone(),
        };
        (Box::new(device), log)
    }

    const LONG: Duration = Duration::from_secs(30);

    #[test]
    fn prints_the_peak_when_a_key_is_released() {
        let stop = Arc::new(AtomicBool::new(false));
        let (device, log) = fake(vec![
            Step::Report(vec![(S, 100)]),
            Step::Report(vec![(S, 255)]),
            Step::Report(vec![]),
            Step::Stop(stop.clone()),
        ]);
        let mut out = Vec::new();
        run(device, LONG, &stop, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("3.60mm    255  (sensor limit)"), "{text}");
        assert_eq!(*log.lock().unwrap(), ["take_over", "hand_back"]);
    }

    #[test]
    fn ctrl_c_ends_it_and_hands_back() {
        let stop = Arc::new(AtomicBool::new(false));
        let (device, log) = fake(vec![Step::Stop(stop.clone())]);
        let started = Instant::now();
        run(device, LONG, &stop, &mut Vec::new()).unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(*log.lock().unwrap(), ["take_over", "hand_back"]);
    }

    #[test]
    fn a_read_error_still_hands_back() {
        let (device, log) = fake(vec![Step::Fail]);
        let stop = AtomicBool::new(false);
        assert!(run(device, LONG, &stop, &mut Vec::new()).is_err());
        assert_eq!(*log.lock().unwrap(), ["take_over", "hand_back"]);
    }

    #[test]
    fn a_panic_still_hands_back() {
        let (device, log) = fake(vec![Step::Panic]);
        let stop = AtomicBool::new(false);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(device, LONG, &stop, &mut Vec::new())
        }));
        assert!(result.is_err());
        assert_eq!(*log.lock().unwrap(), ["take_over", "hand_back"]);
    }

    #[test]
    fn ends_after_the_duration() {
        let (device, log) = fake(vec![]);
        let stop = AtomicBool::new(false);
        run(device, Duration::from_millis(20), &stop, &mut Vec::new()).unwrap();
        assert_eq!(*log.lock().unwrap(), ["take_over", "hand_back"]);
    }
}
