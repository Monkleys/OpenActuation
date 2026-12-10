//! Single-instance lock and the `show`/`quit` channel: a named pipe on Windows, a Unix socket
//! on macOS. Only the current user can connect.

use std::time::Duration;

pub use self::sys::Listener;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Quit,
}

impl Command {
    fn as_str(self) -> &'static str {
        match self {
            Command::Show => "show",
            Command::Quit => "quit",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "show" => Some(Command::Show),
            "quit" => Some(Command::Quit),
            _ => None,
        }
    }
}

/// One per user; tests use their own names.
#[derive(Clone, Debug)]
pub struct Endpoint {
    name: String,
}

impl Default for Endpoint {
    fn default() -> Self {
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_default();
        Self::named(&format!("openactuation-{user}"))
    }
}

impl Endpoint {
    pub fn named(name: &str) -> Self {
        Self {
            name: name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect(),
        }
    }

    /// `None` if another instance holds it.
    pub fn bind(&self) -> Option<Listener> {
        sys::Listener::bind(&self.name)
    }

    /// False if nothing is running.
    pub fn send(&self, cmd: Command) -> bool {
        sys::request(&self.name, cmd.as_str()).is_some_and(|reply| reply.trim() == "ok")
    }

    pub fn is_running(&self) -> bool {
        sys::is_running(&self.name)
    }
}

pub fn serve(listener: Listener, on_command: impl Fn(Command) + Send + 'static) {
    std::thread::spawn(move || {
        listener.accept_loop(|text| {
            let cmd = Command::parse(text)?;
            on_command(cmd);
            Some("ok")
        })
    });
}

const CLIENT_TIMEOUT: Duration = Duration::from_secs(2);

#[cfg(unix)]
mod sys {
    use super::CLIENT_TIMEOUT;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    fn path(name: &str) -> PathBuf {
        crate::paths::data_dir().join(format!("{name}.sock"))
    }

    pub struct Listener(UnixListener);

    impl Listener {
        pub fn bind(name: &str) -> Option<Self> {
            let path = path(name);
            if UnixStream::connect(&path).is_ok() {
                return None;
            }
            let _ = std::fs::create_dir_all(path.parent()?);
            let _ = std::fs::remove_file(&path); // left over from a crash
            let listener = UnixListener::bind(&path).ok()?;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
            Some(Self(listener))
        }

        pub fn accept_loop(self, handle: impl Fn(&str) -> Option<&'static str>) {
            for stream in self.0.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(CLIENT_TIMEOUT));
                let mut line = String::new();
                if BufReader::new(&stream).read_line(&mut line).is_ok() {
                    if let Some(reply) = handle(&line) {
                        let _ = (&stream).write_all(format!("{reply}\n").as_bytes());
                    }
                }
            }
        }
    }

    pub fn request(name: &str, cmd: &str) -> Option<String> {
        let mut stream = UnixStream::connect(path(name)).ok()?;
        stream.set_read_timeout(Some(CLIENT_TIMEOUT)).ok()?;
        stream.write_all(format!("{cmd}\n").as_bytes()).ok()?;
        let mut reply = String::new();
        BufReader::new(&stream).read_line(&mut reply).ok()?;
        Some(reply)
    }

    pub fn is_running(name: &str) -> bool {
        UnixStream::connect(path(name)).is_ok()
    }
}

#[cfg(windows)]
mod sys {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE,
        GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn pipe_name(name: &str) -> Vec<u16> {
        wide(&format!(r"\\.\pipe\{name}"))
    }

    fn user_sid() -> Option<String> {
        // SAFETY: token and buffers are checked and freed.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut buf = vec![0u8; 256];
            let mut len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenUser,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut len,
            );
            CloseHandle(token);
            if ok == 0 {
                return None;
            }
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut text: *mut u16 = std::ptr::null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
                return None;
            }
            let n = (0..).take_while(|&i| *text.add(i) != 0).count();
            let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
            LocalFree(text.cast());
            Some(sid)
        }
    }

    struct Pipe(HANDLE);
    // SAFETY: a pipe handle can be used from any thread.
    unsafe impl Send for Pipe {}

    pub struct Listener(Pipe);

    impl Listener {
        pub fn bind(name: &str) -> Option<Self> {
            // only this user (elevated or not) and SYSTEM may connect
            let sddl = wide(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{})", user_sid()?));
            // SAFETY: the descriptor is freed after the pipe is created.
            unsafe {
                let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
                if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut sd,
                    std::ptr::null_mut(),
                ) == 0
                {
                    return None;
                }
                let sa = SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd,
                    bInheritHandle: 0,
                };
                // FIRST_PIPE_INSTANCE fails if another instance already owns the name
                let handle = CreateNamedPipeW(
                    pipe_name(name).as_ptr(),
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    1,
                    64,
                    64,
                    0,
                    &sa,
                );
                LocalFree(sd);
                (handle != INVALID_HANDLE_VALUE).then_some(Self(Pipe(handle)))
            }
        }

        pub fn accept_loop(self, handle: impl Fn(&str) -> Option<&'static str>) {
            let pipe = self.0.0;
            loop {
                // SAFETY: one pipe instance, served one client at a time.
                unsafe {
                    if ConnectNamedPipe(pipe, std::ptr::null_mut()) == 0
                        && GetLastError() != ERROR_PIPE_CONNECTED
                    {
                        // a client that already left (ERROR_NO_DATA) keeps the pipe busy until reset
                        DisconnectNamedPipe(pipe);
                        continue;
                    }
                    let mut buf = [0u8; 64];
                    let mut n = 0u32;
                    if ReadFile(
                        pipe,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                        &mut n,
                        std::ptr::null_mut(),
                    ) != 0
                    {
                        if let Some(reply) = handle(&String::from_utf8_lossy(&buf[..n as usize])) {
                            let reply = format!("{reply}\n");
                            let mut written = 0u32;
                            WriteFile(
                                pipe,
                                reply.as_ptr(),
                                reply.len() as u32,
                                &mut written,
                                std::ptr::null_mut(),
                            );
                            FlushFileBuffers(pipe);
                        }
                    }
                    DisconnectNamedPipe(pipe);
                }
            }
        }
    }

    fn connect(name: &str) -> Option<Pipe> {
        let pipe = pipe_name(name);
        for _ in 0..2 {
            // SAFETY: plain file open on a pipe name.
            let handle = unsafe {
                CreateFileW(
                    pipe.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                return Some(Pipe(handle));
            }
            // SAFETY: no arguments.
            if unsafe { GetLastError() } != ERROR_PIPE_BUSY
                || unsafe {
                    WaitNamedPipeW(pipe.as_ptr(), super::CLIENT_TIMEOUT.as_millis() as u32)
                } == 0
            {
                return None;
            }
        }
        None
    }

    impl Drop for Pipe {
        fn drop(&mut self) {
            // SAFETY: the handle is owned.
            unsafe { CloseHandle(self.0) };
        }
    }

    pub fn request(name: &str, cmd: &str) -> Option<String> {
        let pipe = connect(name)?;
        let msg = format!("{cmd}\n");
        let mut n = 0u32;
        let mut buf = [0u8; 64];
        // SAFETY: buffers outlive the calls.
        unsafe {
            if WriteFile(
                pipe.0,
                msg.as_ptr(),
                msg.len() as u32,
                &mut n,
                std::ptr::null_mut(),
            ) == 0
            {
                return None;
            }
            if ReadFile(
                pipe.0,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut n,
                std::ptr::null_mut(),
            ) == 0
            {
                return None;
            }
        }
        Some(String::from_utf8_lossy(&buf[..n as usize]).into_owned())
    }

    pub fn is_running(name: &str) -> bool {
        // SAFETY: no arguments.
        connect(name).is_some() || unsafe { GetLastError() } == ERROR_PIPE_BUSY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn endpoint(test: &str) -> Endpoint {
        Endpoint::named(&format!("openactuation-test-{test}-{}", std::process::id()))
    }

    #[test]
    fn commands_reach_the_running_instance() {
        let ep = endpoint("commands");
        let (tx, rx) = mpsc::channel();
        serve(ep.bind().expect("bind"), move |cmd| tx.send(cmd).unwrap());
        assert!(ep.is_running());
        assert!(ep.send(Command::Show));
        assert!(ep.send(Command::Quit));
        assert_eq!(rx.recv_timeout(CLIENT_TIMEOUT).unwrap(), Command::Show);
        assert_eq!(rx.recv_timeout(CLIENT_TIMEOUT).unwrap(), Command::Quit);
    }

    #[test]
    fn second_instance_cannot_bind() {
        let ep = endpoint("single");
        let _first = ep.bind().expect("bind");
        assert!(ep.bind().is_none());
    }

    #[test]
    fn nothing_running() {
        let ep = endpoint("none");
        assert!(!ep.is_running());
        assert!(!ep.send(Command::Quit));
    }

    #[test]
    fn unknown_commands_are_ignored() {
        assert_eq!(Command::parse("GET / HTTP/1.1"), None);
        assert_eq!(Command::parse("quit\n"), Some(Command::Quit));
    }
}
