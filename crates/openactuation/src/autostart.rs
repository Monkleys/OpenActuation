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
pub use self::windows::{
    admin_path, elevated_helper, installed_path, secure_login_task, set, start_installed, status,
};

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
    //! Without admin rights: a per-user Run entry starting a copy in the user's own folder.
    //! With admin rights: a Task Scheduler task starting a copy in Program Files. That task
    //! runs elevated at every login without asking, so what it starts must be out of reach of
    //! programs running as the user; Program Files is writable only by administrators.

    use super::*;
    use crate::win::{UserSid, program_files, system32, wide};
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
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
    const EXE: &str = "openactuation.exe";

    /// The copy the Run entry starts.
    pub fn installed_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Programs").join("openactuation").join(EXE)
    }

    fn admin_dir() -> Result<PathBuf> {
        program_files()
            .map(|p| p.join("openactuation"))
            .ok_or_else(|| "cannot find the Program Files folder".into())
    }

    /// The copy the login task starts.
    pub fn admin_path() -> Result<PathBuf> {
        admin_dir().map(|d| d.join(EXE))
    }

    /// By full path: a `schtasks.exe` next to this executable would otherwise run first.
    fn schtasks() -> Command {
        Command::new(system32().join("schtasks.exe"))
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
        let (key, value, data) = (wide(RUN_KEY), wide(RUN_VALUE), wide(launch_command()));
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
        run(schtasks().args(["/Query", "/TN", TASK_NAME])).is_ok()
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    /// `user` is a SID string; `exe` the program to start.
    pub(super) fn task_xml(user: &str, exe: &Path) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>openactuation: adjustable actuation for analog keyboards</Description>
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
            user = xml_escape(user),
            exe = xml_escape(&exe.to_string_lossy()),
        )
    }

    /// Needs admin rights. The XML file goes in the admin-only folder, not the user's temp
    /// folder, where a program running as the user could swap it before it is read.
    fn register_task(exe: &Path) -> Result<()> {
        let user = UserSid::current()
            .and_then(|s| s.string())
            .ok_or("cannot read this process's user")?;
        // schtasks expects the XML file as UTF-16 with a byte order mark.
        let path = admin_dir()?.join("task.xml");
        let mut bytes = vec![0xFF, 0xFE];
        for unit in task_xml(&user, exe).encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(&path, bytes)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        let result = run(schtasks()
            .args(["/Create", "/TN", TASK_NAME, "/F", "/XML"])
            .arg(&path));
        let _ = std::fs::remove_file(&path);
        result.map(|_| ())
    }

    fn delete_task() -> Result<()> {
        run(schtasks().args(["/Delete", "/TN", TASK_NAME, "/F"])).map(|_| ())
    }

    /// The program the task starts, as registered.
    fn task_command() -> Option<String> {
        parse_task_command(&run(schtasks().args(["/Query", "/TN", TASK_NAME, "/XML"])).ok()?)
    }

    pub(super) fn parse_task_command(xml: &str) -> Option<String> {
        let start = xml.find("<Command>")? + "<Command>".len();
        let end = start + xml[start..].find("</Command>")?;
        let text = xml[start..end]
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&");
        Some(text.trim().trim_matches('"').to_string())
    }

    /// Needs admin rights. A running copy can't be deleted, so it goes at the next restart.
    fn remove_admin_copy() {
        let Ok(dir) = admin_dir() else { return };
        let exe = dir.join(EXE);
        if exe.exists() && std::fs::remove_file(&exe).is_err() {
            // SAFETY: NUL-terminated paths; a null target means delete. The file is queued
            // before its folder, so the folder is empty by the time it goes.
            unsafe {
                MoveFileExW(
                    wide(&exe).as_ptr(),
                    std::ptr::null(),
                    MOVEFILE_DELAY_UNTIL_REBOOT,
                );
                MoveFileExW(
                    wide(&dir).as_ptr(),
                    std::ptr::null(),
                    MOVEFILE_DELAY_UNTIL_REBOOT,
                );
            }
            log::info!("{} is in use; it goes at the next restart", exe.display());
            return;
        }
        let _ = std::fs::remove_dir(&dir);
    }

    fn is_admin() -> bool {
        // SAFETY: no arguments.
        unsafe { IsUserAnAdmin() != 0 }
    }

    /// Runs this binary again with admin rights (UAC prompt) and returns its exit code.
    fn run_elevated(args: &str) -> Result<u32> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let (verb, file, params) = (wide("runas"), wide(&exe), wide(args));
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

    /// Asks for admin rights only when the task or the Program Files copy changes.
    pub fn set(enabled: bool, admin: bool) -> Result<()> {
        let has_task = task_exists();
        let has_admin_copy = admin_path().is_ok_and(|p| p.exists());
        let needs_admin = (enabled && admin) || has_task || has_admin_copy;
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
                let exe = admin_path()?;
                copy_self_to(&exe)?;
                register_task(&exe)?;
                remove_run_entry();
            }
            (true, false) => {
                copy_self_to(&installed_path())?;
                set_run_entry()?;
                if has_task {
                    delete_task()?;
                }
                remove_admin_copy();
            }
            (false, _) => {
                remove_run_entry();
                if has_task {
                    delete_task()?;
                }
                remove_admin_copy();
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

    /// Version 0.1.0 pointed the login task at the copy in the user's folder, where any program
    /// running as the user could replace it and be started elevated at the next login. A copy
    /// started by that task runs elevated, so it moves the task to Program Files without asking.
    pub fn secure_login_task() {
        if !is_admin() {
            return;
        }
        let Some(command) = task_command() else {
            return;
        };
        let Ok(safe) = admin_path() else { return };
        if Path::new(&command) == safe {
            return;
        }
        log::info!(
            "moving the login task's program from {command} to {}",
            safe.display()
        );
        if let Err(e) = apply(true, true, true) {
            log::warn!("cannot move the login task to Program Files: {e}");
        }
    }

    pub fn start_installed() -> Result<()> {
        if task_exists() {
            run(schtasks().args(["/Run", "/TN", TASK_NAME])).map(|_| ())
        } else {
            Command::new(installed_path())
                .args(["run", "--background"])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("cannot start {}: {e}", installed_path().display()))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_task_starts_the_program_files_copy_as_this_user() {
            let user = UserSid::current().unwrap().string().unwrap();
            let exe = admin_path().unwrap();
            let xml = task_xml(&user, &exe);
            assert!(xml.contains(&format!("<UserId>{user}</UserId>")));
            assert!(xml.contains(&format!("<Command>\"{}\"</Command>", exe.display())));
            assert!(exe.starts_with(program_files().unwrap()));
        }

        #[test]
        fn task_xml_escapes_its_values() {
            let xml = task_xml("a<b>&\"'", Path::new(r"C:\x&y\<z>.exe"));
            assert!(xml.contains("<UserId>a&lt;b&gt;&amp;&quot;&apos;</UserId>"));
            assert!(
                xml.contains(r#"<Command>"C:\x&amp;y\&lt;z&gt;.exe"</Command>"#),
                "{xml}"
            );
        }

        #[test]
        fn reads_the_registered_command() {
            let exe = Path::new(r"C:\Program Files\open & actuation\openactuation.exe");
            let xml = task_xml("S-1-5-21-1", exe);
            assert_eq!(parse_task_command(&xml).as_deref(), exe.to_str());
            assert_eq!(parse_task_command("<Task></Task>"), None);
        }

        #[test]
        fn schtasks_is_run_from_system32() {
            let cmd = schtasks();
            let program = Path::new(cmd.get_program());
            assert!(program.is_absolute());
            assert!(program.starts_with(system32()));
            assert!(program.exists());
        }

        #[test]
        fn the_user_copy_is_in_the_users_folder() {
            let p = installed_path();
            assert!(p.starts_with(std::env::var_os("LOCALAPPDATA").unwrap()));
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

    const LAUNCHCTL: &str = "/bin/launchctl";

    fn domain() -> String {
        // SAFETY: no arguments; cannot fail.
        format!("gui/{}", unsafe { libc::getuid() })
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
            let _ = run(Command::new(LAUNCHCTL).args(["enable", &format!("{}/{LABEL}", domain())]));
        } else {
            // launchd doesn't restart a clean exit, so removing the file is enough
            let _ = std::fs::remove_file(plist_path());
        }
        log::info!("start at login: {enabled}");
        Ok(())
    }

    pub fn start_installed() -> Result<()> {
        let domain = domain();
        let _ = run(Command::new(LAUNCHCTL).args(["bootout", &format!("{domain}/{LABEL}")]));
        run(Command::new(LAUNCHCTL)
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
