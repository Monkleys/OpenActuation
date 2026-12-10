// GUI subsystem on Windows so no console window opens; terminal commands attach to the
// parent console instead.
#![cfg_attr(windows, windows_subsystem = "windows")]

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use openactuation::app::{self, Shared, Timing};
use openactuation::control::{self, Command, Endpoint};
use openactuation::{autostart, gui, logger, paths, platform};
use openactuation_core::device::{Depths, DeviceSource};
use openactuation_core::settings::Settings;
use openactuation_devices::Registry;
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Adjustable actuation for analog keyboards. Run without a command to open the settings window.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
    /// More detail in the log. Set OA_LOG=trace to also log key events (everything typed).
    #[arg(long, short, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run without opening the settings window.
    Run {
        #[arg(long, hide = true)]
        background: bool,
        /// No tray icon and no window.
        #[arg(long)]
        headless: bool,
    },
    /// Start at login and start now.
    Install {
        /// Windows: start without admin rights.
        #[arg(long)]
        no_admin: bool,
    },
    /// Remove the login item and the installed copy. Settings are kept.
    Uninstall,
    /// Stop the running copy and return every supported keyboard to normal typing.
    Stop,
    /// Print each key press and its depth. The keyboard doesn't type meanwhile.
    Monitor {
        #[arg(long, default_value_t = 20)]
        seconds: u64,
    },
    /// List a keyboard's HID interfaces and print its raw reports, for adding a driver.
    Probe {
        /// USB vendor and product id, such as 1532:0266.
        id: String,
        #[arg(long, default_value_t = 20)]
        seconds: u64,
    },
    /// Print the udev rules that let openactuation use the keyboard and type without root.
    #[cfg(target_os = "linux")]
    UdevRules,
    #[command(hide = true)]
    Startup {
        #[arg(value_parser = ["on", "off"])]
        state: String,
        #[arg(long)]
        admin: bool,
    },
}

fn main() -> ExitCode {
    attach_parent_console();
    let cli = Cli::parse();
    let to_file = matches!(
        cli.command,
        None | Some(Cmd::Run { .. } | Cmd::Install { .. } | Cmd::Uninstall | Cmd::Startup { .. })
    );
    logger::init(to_file.then(paths::log_file).as_deref(), cli.verbose);

    let result = match cli.command {
        None => run(true, false),
        Some(Cmd::Run { headless, .. }) => run(false, headless),
        Some(Cmd::Install { no_admin }) => install(!no_admin),
        Some(Cmd::Uninstall) => uninstall(),
        Some(Cmd::Stop) => stop(),
        Some(Cmd::Monitor { seconds }) => monitor(seconds.min(60)),
        Some(Cmd::Probe { id, seconds }) => probe(&id, seconds.min(120)),
        Some(Cmd::Startup { state, admin }) => startup(state == "on", admin),
        #[cfg(target_os = "linux")]
        Some(Cmd::UdevRules) => {
            print!("{}", openactuation_devices::udev_rules());
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("{e:#}");
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(open_window: bool, headless: bool) -> Result<()> {
    let endpoint = Endpoint::default();
    let Some(listener) = endpoint.bind() else {
        if open_window {
            endpoint.send(Command::Show);
        }
        log::info!("already running");
        return Ok(());
    };
    let registry = Registry::new().context("cannot access USB devices")?;
    let path = app::settings_path();
    let settings = Settings::load(&path, &openactuation_devices::legacy_settings());
    let shared = Shared::new(settings, Some(path));
    app::install_panic_hook(shared.clone());
    {
        let shared = shared.clone();
        ctrlc::set_handler(move || shared.quit.store(true, Ordering::SeqCst))
            .context("cannot handle Ctrl+C")?;
    }
    log::info!("openactuation {} running", env!("CARGO_PKG_VERSION"));
    let engine = app::spawn_engine(
        Box::new(registry),
        platform::native,
        shared.clone(),
        Timing::default(),
    )
    .context("cannot start the engine thread")?;
    if headless {
        let s = shared.clone();
        control::serve(listener, move |cmd| {
            if cmd == Command::Quit {
                s.quit.store(true, Ordering::SeqCst);
            }
        });
        engine
            .join()
            .map_err(|_| anyhow!("the engine thread panicked"))?;
        return Ok(());
    }
    gui::run(shared, engine, listener, open_window)
}

fn quit_running() -> bool {
    let endpoint = Endpoint::default();
    if !endpoint.send(Command::Quit) {
        return false;
    }
    let until = Instant::now() + Duration::from_secs(5);
    while endpoint.is_running() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

#[cfg(target_os = "linux")]
const UDEV_RULES: &str = "/etc/udev/rules.d/70-openactuation.rules";

fn install(admin: bool) -> Result<()> {
    quit_running();
    autostart::set(true, admin)
        .map_err(|e| anyhow!(e))
        .context("cannot turn on start at login")?;
    autostart::start_installed()
        .map_err(|e| anyhow!(e))
        .context("cannot start the installed copy")?;
    println!("Installed: openactuation starts at login and is running now.");
    #[cfg(target_os = "linux")]
    if !std::path::Path::new(UDEV_RULES).exists() {
        println!(
            "Without root it needs udev rules to use the keyboard. Install them with:\n  \
             openactuation udev-rules | sudo tee {UDEV_RULES}\n  \
             sudo udevadm control --reload && sudo udevadm trigger"
        );
    }
    Ok(())
}

fn uninstall() -> Result<()> {
    quit_running();
    autostart::set(false, false)
        .map_err(|e| anyhow!(e))
        .context("cannot turn off start at login")?;
    autostart::remove_installed_copy();
    println!(
        "Uninstalled. Settings are kept in {}",
        paths::config_dir().display()
    );
    Ok(())
}

fn startup(enabled: bool, admin: bool) -> Result<()> {
    #[cfg(windows)]
    let result = autostart::elevated_helper(enabled, admin);
    #[cfg(not(windows))]
    let result = autostart::set(enabled, admin);
    result.map_err(|e| anyhow!(e))
}

fn stop() -> Result<()> {
    if quit_running() {
        println!("Stopped.");
    } else {
        println!("openactuation was not running.");
    }
    let count = Registry::new()
        .and_then(|mut r| r.hand_back_all())
        .context("cannot return the keyboard to normal typing")?;
    println!("{count} keyboard(s) type normally.");
    Ok(())
}

fn monitor(seconds: u64) -> Result<()> {
    if Endpoint::default().is_running() {
        bail!("openactuation is running; stop it first with `openactuation stop`");
    }
    let mut device = Registry::new()?
        .detect()
        .context("cannot open the keyboard")?;
    let travel = device.info().full_travel_mm;
    device.take_over()?;
    println!(
        "{}: the keyboard won't type for {seconds} s. Press the keys you want to check.",
        device.info().name
    );
    println!("{:<14} {:>8} {:>6}", "key", "peak", "of 255");
    let mut peaks = Depths::new();
    let until = Instant::now() + Duration::from_secs(seconds);
    let result = (|| -> Result<()> {
        while Instant::now() < until {
            let mut next = device.read(2)?;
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
                    println!(
                        "{:<14} {:>6.2}mm {peak:>6}{note}",
                        key.name(),
                        f64::from(peak) / 255.0 * travel
                    );
                }
                next = device.read(0)?;
            }
        }
        Ok(())
    })();
    device.hand_back()?;
    println!("Done; the keyboard types normally again.");
    result
}

fn probe(id: &str, seconds: u64) -> Result<()> {
    let (vid, pid) = id
        .split_once(':')
        .and_then(|(v, p)| {
            Some((
                u16::from_str_radix(v, 16).ok()?,
                u16::from_str_radix(p, 16).ok()?,
            ))
        })
        .ok_or_else(|| anyhow!("expected a USB id like 1532:0266, got {id}"))?;
    openactuation_devices::probe::probe(vid, pid, seconds, &mut std::io::stdout().lock())?;
    Ok(())
}

fn attach_parent_console() {
    #[cfg(windows)]
    // SAFETY: no pointers; fails harmlessly without a parent console.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
