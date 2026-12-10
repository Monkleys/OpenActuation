//! Single-instance lock and the `show`/`quit` channel: a named pipe on Windows, a Unix socket
//! on macOS and Linux. Only the current user can connect, and a client only talks to a server
//! that belongs to the same user.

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

/// What `Endpoint::bind` found.
pub enum Bind {
    /// This is the only instance.
    Listening(Listener),
    /// Another instance of this user is running.
    Running,
    /// The channel can't be used (such as a pipe name taken by another user). The app still
    /// runs, without the channel.
    Unavailable(String),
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

    pub fn bind(&self) -> Bind {
        sys::bind(&self.name)
    }

    /// False if nothing of this user is running.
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
/// Longer than any command.
const MAX_MESSAGE: usize = 64;

#[cfg(unix)]
mod sys {
    use super::{Bind, CLIENT_TIMEOUT, MAX_MESSAGE};
    use std::fs::{File, OpenOptions};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        crate::paths::data_dir()
    }

    fn socket(name: &str) -> PathBuf {
        dir().join(format!("{name}.sock"))
    }

    pub struct Listener {
        socket: UnixListener,
        /// Held while this instance runs; the kernel lets go of it however the process ends.
        _lock: File,
    }

    /// The lock decides which instance runs, so two starting at once can't both take the
    /// socket (connecting and then binding leaves a window between the two).
    pub fn bind(name: &str) -> Bind {
        let dir = dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return Bind::Unavailable(format!("cannot create {}: {e}", dir.display()));
        }
        // the socket and the log are this user's business only
        if let Err(e) = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)) {
            log::warn!("cannot restrict {}: {e}", dir.display());
        }
        let lock_path = dir.join(format!("{name}.lock"));
        let lock = match OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(&lock_path)
        {
            Ok(f) => f,
            Err(e) => {
                return Bind::Unavailable(format!("cannot open {}: {e}", lock_path.display()));
            }
        };
        // SAFETY: a valid descriptor that `lock` owns.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let e = std::io::Error::last_os_error();
            return if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
                Bind::Running
            } else {
                Bind::Unavailable(format!("cannot lock {}: {e}", lock_path.display()))
            };
        }
        let path = socket(name);
        // a version from before the lock file may hold the socket
        if UnixStream::connect(&path).is_ok() {
            return Bind::Running;
        }
        let _ = std::fs::remove_file(&path); // left over from a crash
        match UnixListener::bind(&path) {
            Ok(socket) => {
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
                Bind::Listening(Listener {
                    socket,
                    _lock: lock,
                })
            }
            Err(e) => Bind::Unavailable(format!("cannot listen on {}: {e}", path.display())),
        }
    }

    impl Listener {
        pub fn accept_loop(self, handle: impl Fn(&str) -> Option<&'static str>) {
            for stream in self.socket.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(CLIENT_TIMEOUT));
                let mut line = String::new();
                if BufReader::new((&stream).take(MAX_MESSAGE as u64))
                    .read_line(&mut line)
                    .is_ok()
                    && let Some(reply) = handle(&line)
                {
                    let _ = (&stream).write_all(format!("{reply}\n").as_bytes());
                }
            }
        }
    }

    pub fn request(name: &str, cmd: &str) -> Option<String> {
        let mut stream = UnixStream::connect(socket(name)).ok()?;
        stream.set_read_timeout(Some(CLIENT_TIMEOUT)).ok()?;
        stream.write_all(format!("{cmd}\n").as_bytes()).ok()?;
        let mut reply = String::new();
        BufReader::new((&stream).take(MAX_MESSAGE as u64))
            .read_line(&mut reply)
            .ok()?;
        Some(reply)
    }

    pub fn is_running(name: &str) -> bool {
        UnixStream::connect(socket(name)).is_ok()
    }
}

#[cfg(windows)]
mod sys {
    use super::{Bind, CLIENT_TIMEOUT, MAX_MESSAGE};
    use crate::win::{UserSid, wide};
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_SUCCESS,
        GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
        SE_KERNEL_OBJECT,
    };
    use windows_sys::Win32::Security::{
        EqualSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
    };

    fn pipe_name(name: &str) -> Vec<u16> {
        wide(format!(r"\\.\pipe\{name}"))
    }

    struct Pipe(HANDLE);
    // SAFETY: a pipe handle can be used from any thread.
    unsafe impl Send for Pipe {}

    impl Drop for Pipe {
        fn drop(&mut self) {
            // SAFETY: the handle is owned.
            unsafe { CloseHandle(self.0) };
        }
    }

    pub struct Listener(Pipe);

    /// Pipe names are shared by every user of the machine, so another user could create ours
    /// first. The pipe's owner tells whose it is: only this user (or an administrator) can
    /// make a pipe owned by this user.
    ///
    /// # Safety
    /// `sid` must be a valid SID.
    unsafe fn owner_is(pipe: &Pipe, sid: PSID) -> bool {
        // SAFETY: the descriptor is freed with LocalFree; `owner` points into it.
        unsafe {
            let mut owner: PSID = std::ptr::null_mut();
            let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
            let rc = GetSecurityInfo(
                pipe.0,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut sd,
            );
            let same = rc == ERROR_SUCCESS && !owner.is_null() && EqualSid(owner, sid) != 0;
            if !sd.is_null() {
                LocalFree(sd);
            }
            same
        }
    }

    enum Found {
        Ours(Pipe),
        /// Ours, serving another client.
        Busy,
        Foreign,
        Nothing,
    }

    fn find(name: &str) -> Found {
        let Some(user) = UserSid::current() else {
            return Found::Nothing;
        };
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
                let pipe = Pipe(handle);
                // SAFETY: `user` lives until the end of the call.
                return if unsafe { owner_is(&pipe, user.psid()) } {
                    Found::Ours(pipe)
                } else {
                    Found::Foreign
                };
            }
            // SAFETY: no arguments.
            match unsafe { GetLastError() } {
                ERROR_PIPE_BUSY => {}
                // another user's pipe doesn't let us in
                ERROR_ACCESS_DENIED => return Found::Foreign,
                _ => return Found::Nothing,
            }
            // SAFETY: a NUL-terminated name.
            if unsafe { WaitNamedPipeW(pipe.as_ptr(), CLIENT_TIMEOUT.as_millis() as u32) } == 0 {
                return Found::Busy;
            }
        }
        Found::Busy
    }

    fn create(name: &str, user: &UserSid) -> Option<Pipe> {
        let sid = user.string()?;
        // owned by this user; only this user (elevated or not) and SYSTEM may connect
        let sddl = wide(format!("O:{sid}D:P(A;;GA;;;SY)(A;;GA;;;{sid})"));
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
            // FIRST_PIPE_INSTANCE fails if the name exists already
            let handle = CreateNamedPipeW(
                pipe_name(name).as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                MAX_MESSAGE as u32,
                MAX_MESSAGE as u32,
                0,
                &sa,
            );
            LocalFree(sd);
            (handle != INVALID_HANDLE_VALUE).then_some(Pipe(handle))
        }
    }

    pub fn bind(name: &str) -> Bind {
        let Some(user) = UserSid::current() else {
            return Bind::Unavailable("cannot read this process's user".into());
        };
        // twice: an instance that was just quitting may have let go of the name meanwhile
        for _ in 0..2 {
            if let Some(pipe) = create(name, &user) {
                return Bind::Listening(Listener(pipe));
            }
            match find(name) {
                Found::Ours(_) | Found::Busy => return Bind::Running,
                Found::Foreign => {
                    return Bind::Unavailable(format!(r"\\.\pipe\{name} belongs to another user"));
                }
                Found::Nothing => {}
            }
        }
        Bind::Unavailable(format!(
            "cannot create \\\\.\\pipe\\{name}: {}",
            std::io::Error::last_os_error()
        ))
    }

    impl Listener {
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
                    let mut buf = [0u8; MAX_MESSAGE];
                    let mut n = 0u32;
                    if ReadFile(
                        pipe,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                        &mut n,
                        std::ptr::null_mut(),
                    ) != 0
                        && let Some(reply) = handle(&String::from_utf8_lossy(&buf[..n as usize]))
                    {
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
                    DisconnectNamedPipe(pipe);
                }
            }
        }
    }

    pub fn request(name: &str, cmd: &str) -> Option<String> {
        let Found::Ours(pipe) = find(name) else {
            return None;
        };
        let msg = format!("{cmd}\n");
        let mut n = 0u32;
        let mut buf = [0u8; MAX_MESSAGE];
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
        matches!(find(name), Found::Ours(_) | Found::Busy)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW;

        #[test]
        fn only_a_pipe_owned_by_this_user_counts_as_ours() {
            let name = format!("openactuation-test-owner-{}", std::process::id());
            let user = UserSid::current().unwrap();
            let _server = create(&name, &user).expect("create");
            let Found::Ours(client) = find(&name) else {
                panic!("our own pipe should be found as ours");
            };
            // SAFETY: a SID made by ConvertStringSidToSidW and freed with LocalFree.
            unsafe {
                let mut everyone: PSID = std::ptr::null_mut();
                assert_ne!(
                    ConvertStringSidToSidW(wide("S-1-1-0").as_ptr(), &mut everyone),
                    0
                );
                assert!(owner_is(&client, user.psid()));
                assert!(!owner_is(&client, everyone));
                LocalFree(everyone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn endpoint(test: &str) -> Endpoint {
        Endpoint::named(&format!("openactuation-test-{test}-{}", std::process::id()))
    }

    fn listening(ep: &Endpoint) -> Listener {
        match ep.bind() {
            Bind::Listening(l) => l,
            Bind::Running => panic!("already running"),
            Bind::Unavailable(why) => panic!("unavailable: {why}"),
        }
    }

    #[test]
    fn commands_reach_the_running_instance() {
        let ep = endpoint("commands");
        let (tx, rx) = mpsc::channel();
        serve(listening(&ep), move |cmd| tx.send(cmd).unwrap());
        assert!(ep.is_running());
        assert!(ep.send(Command::Show));
        assert!(ep.send(Command::Quit));
        assert_eq!(rx.recv_timeout(CLIENT_TIMEOUT).unwrap(), Command::Show);
        assert_eq!(rx.recv_timeout(CLIENT_TIMEOUT).unwrap(), Command::Quit);
    }

    #[test]
    fn second_instance_cannot_bind() {
        let ep = endpoint("single");
        let _first = listening(&ep);
        assert!(matches!(ep.bind(), Bind::Running));
    }

    #[test]
    fn the_name_is_free_again_after_the_instance_ends() {
        let ep = endpoint("free");
        drop(listening(&ep));
        let _second = listening(&ep);
    }

    #[test]
    fn simultaneous_starts_yield_one_instance() {
        let ep = endpoint("race");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let results: Vec<_> = (0..8)
            .map(|_| {
                let (ep, barrier) = (ep.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    ep.bind()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        let listening = results
            .iter()
            .filter(|b| matches!(b, Bind::Listening(_)))
            .count();
        assert_eq!(listening, 1);
        assert!(
            results
                .iter()
                .all(|b| matches!(b, Bind::Listening(_) | Bind::Running))
        );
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

    #[cfg(unix)]
    #[test]
    fn the_socket_and_its_folder_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let ep = endpoint("private");
        let _l = listening(&ep);
        let dir = crate::paths::data_dir();
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(format!("{}.sock", ep.name))), 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn long_messages_are_cut_off() {
        use std::io::{Read, Write};
        let ep = endpoint("long");
        let (tx, rx) = mpsc::channel();
        serve(listening(&ep), move |cmd| tx.send(cmd).unwrap());
        let path = crate::paths::data_dir().join(format!("{}.sock", ep.name));
        let mut s = std::os::unix::net::UnixStream::connect(path).unwrap();
        // no newline: the server must stop reading at MAX_MESSAGE, not wait for one
        let _ = s.write_all(&vec![b'x'; 1 << 20]);
        let mut reply = String::new();
        let _ = s.read_to_string(&mut reply);
        assert!(reply.is_empty());
        assert!(rx.try_recv().is_err());
        // and it still serves the next client
        assert!(ep.send(Command::Show));
    }
}
