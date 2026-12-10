//! Start at login. Windows: a per-user Run entry, or a Task Scheduler task when the app
//! needs admin rights to type into elevated programs. macOS: a LaunchAgent. Linux: an XDG
//! autostart entry.

use std::path::{Path, PathBuf};
use std::process::Command;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    pub enabled: bool,
    /// Windows only.
    pub admin: bool,
}

fn copy_self_to(dest: &Path) -> Result<()> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if me.canonicalize().ok() == dest.canonicalize().ok() {
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    // the old copy may still be exiting
    let mut last = None;
    for _ in 0..20 {
        match std::fs::copy(&me, dest) {
            Ok(_) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Err(format!(
        "cannot copy to {}: {}",
        dest.display(),
        last.map(|e| e.to_string()).unwrap_or_default()
    ))
}

#[cfg(any(windows, target_os = "macos"))]
fn run(cmd: &mut Command) -> Result<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd
        .output()
        .map_err(|e| format!("cannot run {:?}: {e}", cmd.get_program()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{:?} failed: {} {}",
            cmd.get_program(),
            String::from_utf8_lossy(&out.stdout).trim(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

pub fn remove_installed_copy() {
    let exe = installed_path();
    let me = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok());
    if exe.exists() && me != exe.canonicalize().ok() {
        let _ = std::fs::remove_file(&exe);
    }
}

#[cfg(windows)]
pub use self::windows::{elevated_helper, installed_path, set, start_installed, status};

#[cfg(target_os = "macos")]
pub use self::macos::{installed_path, set, start_installed, status};

#[cfg(target_os = "linux")]
pub use self::linux::{installed_path, set, start_installed, status};

#[cfg(unix)]
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, INFINITE, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::{
        IsUserAnAdmin, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };

    const TASK_NAME: &str = "openactuation";
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "openactuation";

    pub fn installed_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Programs")
            .join("openactuation")
            .join("openactuation.exe")
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn launch_command() -> String {
        format!("\"{}\" run --background", installed_path().display())
    }

    fn run_entry_exists() -> bool {
        let (key, value) = (wide(RUN_KEY), wide(RUN_VALUE));
        // SAFETY: null buffer asks only whether the value exists.
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) == ERROR_SUCCESS
        }
    }

    fn set_run_entry() -> Result<()> {
        let (key, value, data) = (wide(RUN_KEY), wide(RUN_VALUE), wide(&launch_command()));
        // SAFETY: data is a NUL-terminated UTF-16 string; its size is passed in bytes.
        let rc = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("cannot write the Run entry (error {rc})"))
        }
    }

    fn remove_run_entry() {
        let (key, value) = (wide(RUN_KEY), wide(RUN_VALUE));
        // SAFETY: plain registry call with NUL-terminated strings.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
    }

    fn task_exists() -> bool {
        run(Command::new("schtasks").args(["/Query", "/TN", TASK_NAME])).is_ok()
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    fn task_xml() -> String {
        let user = format!(
            "{}\\{}",
            std::env::var("USERDOMAIN").unwrap_or_default(),
            std::env::var("USERNAME").unwrap_or_default()
        );
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>openactuation: adjustable actuation for the Razer Huntsman V2 Analog</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>3</Count>
    </RestartOnFailure>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>"{exe}"</Command>
      <Arguments>run --background</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
            user = xml_escape(&user),
            exe = xml_escape(&installed_path().to_string_lossy()),
        )
    }

    fn register_task() -> Result<()> {
        // schtasks expects the XML file as UTF-16 with a byte order mark.
        let path = std::env::temp_dir().join("openactuation-task.xml");
        let mut bytes = vec![0xFF, 0xFE];
        for unit in task_xml().encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        let result = run(Command::new("schtasks")
            .args(["/Create", "/TN", TASK_NAME, "/F", "/XML"])
            .arg(&path));
        let _ = std::fs::remove_file(&path);
        result.map(|_| ())
    }

    fn delete_task() -> Result<()> {
        run(Command::new("schtasks").args(["/Delete", "/TN", TASK_NAME, "/F"])).map(|_| ())
    }

    fn is_admin() -> bool {
        // SAFETY: no arguments.
        unsafe { IsUserAnAdmin() != 0 }
    }

    /// Runs this binary again with admin rights (UAC prompt) and returns its exit code.
    fn run_elevated(args: &str) -> Result<u32> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let (verb, file, params) = (wide("runas"), wide(&exe.to_string_lossy()), wide(args));
        // SAFETY: the strings outlive the call; the process handle is waited on and closed.
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = params.as_ptr();
            info.nShow = 0;
            if ShellExecuteExW(&mut info) == 0 {
                return Err("administrator rights were not granted".into());
            }
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 1u32;
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
            Ok(code)
        }
    }

    pub fn status() -> Status {
        if task_exists() {
            Status {
                enabled: true,
                admin: true,
            }
        } else {
            Status {
                enabled: run_entry_exists(),
                admin: false,
            }
        }
    }

    /// Asks for admin rights only when the Task Scheduler task changes.
    pub fn set(enabled: bool, admin: bool) -> Result<()> {
        if enabled {
            copy_self_to(&installed_path())?;
        }
        let has_task = task_exists();
        let needs_admin = (enabled && admin) || has_task;
        if needs_admin && !is_admin() {
            let args = format!(
                "startup {}{}",
                if enabled { "on" } else { "off" },
                if admin { " --admin" } else { "" }
            );
            let code = run_elevated(&args)?;
            return if code == 0 {
                Ok(())
            } else {
                Err(format!("changing the login task failed (exit code {code})"))
            };
        }
        apply(enabled, admin, has_task)
    }

    fn apply(enabled: bool, admin: bool, has_task: bool) -> Result<()> {
        match (enabled, admin) {
            (true, true) => {
                register_task()?;
                remove_run_entry();
            }
            (true, false) => {
                set_run_entry()?;
                if has_task {
                    delete_task()?;
                }
            }
            (false, _) => {
                remove_run_entry();
                if has_task {
                    delete_task()?;
                }
            }
        }
        log::info!(
            "start at login: {enabled}, with admin rights: {}",
            enabled && admin
        );
        Ok(())
    }

    /// The hidden `startup` command, run with admin rights by `set`.
    pub fn elevated_helper(enabled: bool, admin: bool) -> Result<()> {
        apply(enabled, admin, task_exists())
    }

    pub fn start_installed() -> Result<()> {
        if task_exists() {
            run(Command::new("schtasks").args(["/Run", "/TN", TASK_NAME])).map(|_| ())
        } else {
            Command::new(installed_path())
                .args(["run", "--background"])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("cannot start {}: {e}", installed_path().display()))
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    const LABEL: &str = "openactuation";

    pub fn installed_path() -> PathBuf {
        home().join("Library/Application Support/openactuation/bin/openactuation")
    }

    fn plist_path() -> PathBuf {
        home()
            .join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist"))
    }

    fn domain() -> Result<String> {
        Ok(format!("gui/{}", run(Command::new("id").arg("-u"))?.trim()))
    }

    fn plist() -> String {
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        let log = crate::paths::data_dir().join("launchd.err.log");
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>run</string>
        <string>--background</string>
    </array>
    <key>RunAtLoad</key><true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key><false/>
    </dict>
    <key>ThrottleInterval</key><integer>5</integer>
    <key>ProcessType</key><string>Interactive</string>
    <key>LimitLoadToSessionType</key><string>Aqua</string>
    <key>StandardErrorPath</key><string>{log}</string>
</dict>
</plist>
"#,
            exe = esc(&installed_path().to_string_lossy()),
            log = esc(&log.to_string_lossy()),
        )
    }

    pub fn status() -> Status {
        Status {
            enabled: plist_path().exists(),
            admin: false,
        }
    }

    /// Takes effect at the next login; `start_installed` loads it now.
    pub fn set(enabled: bool, _admin: bool) -> Result<()> {
        if enabled {
            copy_self_to(&installed_path())?;
            let file = plist_path();
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            let _ = std::fs::create_dir_all(crate::paths::data_dir());
            std::fs::write(&file, plist()).map_err(|e| e.to_string())?;
            // clears a "disabled" override left by `launchctl disable`
            if let Ok(domain) = domain() {
                let _ =
                    run(Command::new("launchctl").args(["enable", &format!("{domain}/{LABEL}")]));
            }
        } else {
            // launchd doesn't restart a clean exit, so removing the file is enough
            let _ = std::fs::remove_file(plist_path());
        }
        log::info!("start at login: {enabled}");
        Ok(())
    }

    pub fn start_installed() -> Result<()> {
        let domain = domain()?;
        let _ = run(Command::new("launchctl").args(["bootout", &format!("{domain}/{LABEL}")]));
        run(Command::new("launchctl")
            .args(["bootstrap", &domain])
            .arg(plist_path()))
        .map(|_| ())
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    pub fn installed_path() -> PathBuf {
        packaged().unwrap_or_else(|| home().join(".local/bin/openactuation"))
    }

    fn packaged() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()
            .filter(|p| p.starts_with("/usr/"))
    }

    fn entry_path() -> PathBuf {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"));
        config.join("autostart/openactuation.desktop")
    }

    fn entry() -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName=openactuation\n\
             Comment=Adjustable actuation for analog keyboards\n\
             Exec=\"{}\" run --background\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            installed_path().display()
        )
    }

    pub fn status() -> Status {
        Status {
            enabled: entry_path().exists(),
            admin: false,
        }
    }

    pub fn set(enabled: bool, _admin: bool) -> Result<()> {
        let file = entry_path();
        if enabled {
            copy_self_to(&installed_path())?;
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
            }
            std::fs::write(&file, entry())
                .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        } else {
            let _ = std::fs::remove_file(&file);
        }
        log::info!("start at login: {enabled}");
        Ok(())
    }

    pub fn start_installed() -> Result<()> {
        Command::new(installed_path())
            .args(["run", "--background"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("cannot start {}: {e}", installed_path().display()))
    }
}
