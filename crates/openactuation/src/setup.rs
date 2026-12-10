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
    !root
        && rules_outdated(
            std::fs::read_to_string(RULES_PATH).ok().as_deref(),
            std::fs::read_to_string(PACKAGED_RULES_PATH).ok().as_deref(),
            &openactuation_devices::udev_rules(),
        )
}

/// udev reads a file in /etc instead of the one of the same name in /usr/lib, so a stale copy in
/// /etc hides the package's current rules.
fn rules_outdated(etc: Option<&str>, packaged: Option<&str>, current: &str) -> bool {
    etc.or(packaged) != Some(current)
}

/// The rules `install_rules` wrote, as opposed to the package's.
pub fn rules_installed_by_app() -> bool {
    std::path::Path::new(RULES_PATH).exists()
}

fn desktop() -> bool {
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// Runs `script` as root: through the desktop's password dialog (pkexec), or `sudo` without a
/// desktop. `input` goes to its stdin.
fn as_root(script: &str, input: &[u8]) -> Result<()> {
    let tool = if desktop() && Path::new("/usr/bin/pkexec").exists() {
        "/usr/bin/pkexec"
    } else {
        "sudo"
    };
    let mut child = Command::new(tool)
        .args(["/bin/sh", "-c", script])
        .stdin(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot run {tool}"))?;
    child
        .stdin
        .take()
        .context("no stdin")?
        .write_all(input)
        .context("cannot pass the rules on")?;
    let status = child.wait().with_context(|| format!("{tool} failed"))?;
    if !status.success() {
        bail!("{tool}: {status}");
    }
    Ok(())
}

const RELOAD: &str =
    "udevadm control --reload && udevadm trigger --subsystem-match=hidraw --subsystem-match=misc";

/// Asks for a password once.
pub fn install_rules() -> Result<()> {
    let rules = openactuation_devices::udev_rules();
    as_root(&format!("cat > {RULES_PATH} && {RELOAD}"), rules.as_bytes())
        .context("the keyboard permissions were not installed")?;
    if needs_rules() {
        bail!("the keyboard permissions were not installed");
    }
    log::info!("installed {RULES_PATH}");
    Ok(())
}

/// Takes back what `install_rules` gave: access to the keyboard and to /dev/uinput, with which
/// any program of the logged-in user can type. Rules a package installed stay until it is
/// removed.
pub fn remove_rules() -> Result<()> {
    as_root(&format!("rm -f {RULES_PATH} && {RELOAD}"), &[])
        .context("the keyboard permissions were not removed")?;
    log::info!("removed {RULES_PATH}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_current_when_the_file_udev_reads_matches() {
        let now = "current";
        assert!(rules_outdated(None, None, now));
        assert!(!rules_outdated(Some(now), None, now));
        assert!(!rules_outdated(None, Some(now), now));
        assert!(!rules_outdated(Some(now), Some("old"), now));
        assert!(rules_outdated(Some("old"), None, now));
        assert!(rules_outdated(None, Some("old"), now));
        // a stale /etc copy hides current packaged rules
        assert!(rules_outdated(Some("old"), Some(now), now));
    }
}
