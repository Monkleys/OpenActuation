//! Logs to stderr and a rotating file. Levels are described in CONTRIBUTING.md.

use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_SIZE: u64 = 1_000_000;

/// The log file, moved to `.log.1` whenever it passes `max` bytes: at startup and while running.
struct Rotating {
    path: PathBuf,
    file: File,
    size: u64,
    max: u64,
}

impl Rotating {
    fn open(path: &Path, max: u64) -> Option<Self> {
        std::fs::create_dir_all(path.parent()?).ok()?;
        let mut r = Self {
            path: path.to_path_buf(),
            file: Self::open_file(path)?,
            size: std::fs::metadata(path).map_or(0, |m| m.len()),
            max,
        };
        if r.size > max {
            r.rotate();
        }
        Some(r)
    }

    fn open_file(path: &Path) -> Option<File> {
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        // what was typed may be in it at trace level
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(path).ok()
    }

    /// Renaming the open file works on Windows too: Rust opens files with delete sharing.
    fn rotate(&mut self) {
        let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
        if let Some(f) = Self::open_file(&self.path) {
            self.file = f;
            self.size = 0;
        }
    }

    fn write(&mut self, line: &[u8]) {
        if self.file.write_all(line).is_ok() {
            self.size += line.len() as u64;
        }
        if self.size > self.max {
            self.rotate();
        }
    }
}

struct Logger {
    file: Option<Mutex<Rotating>>,
}

impl Log for Logger {
    fn enabled(&self, m: &Metadata) -> bool {
        m.target().starts_with("openactuation")
    }

    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {} {}\n",
            timestamp(),
            r.level(),
            r.target(),
            r.args()
        );
        eprint!("{line}");
        if let Some(file) = &self.file
            && let Ok(mut f) = file.lock()
        {
            f.write(line.as_bytes());
        }
    }

    fn flush(&self) {}
}

/// The level comes from `OA_LOG`, else `--verbose`.
pub fn init(path: Option<&Path>, verbose: bool) {
    let level = std::env::var("OA_LOG")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(if verbose {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        });
    let file = path.and_then(|p| Rotating::open(p, MAX_SIZE));
    if log::set_boxed_logger(Box::new(Logger {
        file: file.map(Mutex::new),
    }))
    .is_ok()
    {
        log::set_max_level(level);
    }
}

fn timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_797), (2026, 12, 10));
    }

    fn temp_log(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oa-log-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("openactuation.log")
    }

    #[test]
    fn rotates_a_large_log_at_startup() {
        let path = temp_log("startup");
        std::fs::write(&path, vec![b'x'; (MAX_SIZE + 1) as usize]).unwrap();
        drop(Rotating::open(&path, MAX_SIZE).unwrap());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        assert!(path.with_extension("log.1").exists());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn rotates_while_running() {
        let path = temp_log("running");
        let mut log = Rotating::open(&path, 100).unwrap();
        let line = [b'y'; 40];
        for _ in 0..3 {
            log.write(&line); // 120 bytes: past the limit on the third
        }
        assert_eq!(
            std::fs::metadata(path.with_extension("log.1"))
                .unwrap()
                .len(),
            120
        );
        log.write(&line);
        drop(log);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 40);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn appends_to_an_existing_log() {
        let path = temp_log("append");
        std::fs::write(&path, b"old\n").unwrap();
        let mut log = Rotating::open(&path, MAX_SIZE).unwrap();
        log.write(b"new\n");
        drop(log);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old\nnew\n");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_the_log() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp_log("mode");
        drop(Rotating::open(&path, MAX_SIZE).unwrap());
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
