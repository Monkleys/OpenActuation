//! Linux: udev rules that let the logged-in user open supported keyboards and create the virtual
//! keyboard, so the app never runs as root. The .deb package installs them; otherwise the app
//! asks for a password once and installs them itself.

use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub const RULES_PATH: &str = "/etc/udev/rules.d/70-openactuation.rules";
const PACKAGED_RULES_PATH: &str = "/usr/lib/udev/rules.d/70-openactuation.rules";

/// Root needs no rules.
pub fn needs_rules() -> bool {
    // SAFETY: no arguments; cannot fail.
    let root = unsafe { libc::geteuid() == 0 };
    let rules = openactuation_devices::udev_rules();
    !root
        && ![RULES_PATH, PACKAGED_RULES_PATH]
            .iter()
            .any(|p| std::fs::read_to_string(p).is_ok_and(|r| r == rules))
}

/// Asks for a password through the desktop's dialog (pkexec), or `sudo` without a desktop.
pub fn install_rules() -> Result<()> {
    let desktop =
        std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
    let tool = if desktop && Path::new("/usr/bin/pkexec").exists() {
        "pkexec"
    } else {
        "sudo"
    };
    let script = format!(
        "cat > {RULES_PATH} && udevadm control --reload && \
         udevadm trigger --subsystem-match=hidraw --subsystem-match=misc"
    );
    let mut child = Command::new(tool)
        .args(["sh", "-c", &script])
        .stdin(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot run {tool}"))?;
    child
        .stdin
        .take()
        .context("no stdin for the rules")?
        .write_all(openactuation_devices::udev_rules().as_bytes())
        .context("cannot pass the rules on")?;
    let status = child.wait().with_context(|| format!("{tool} failed"))?;
    if !status.success() || needs_rules() {
        bail!("the keyboard permissions were not installed ({tool}: {status})");
    }
    log::info!("installed {RULES_PATH}");
    Ok(())
}
