//! Windows helpers shared by the control channel and start at login.

use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, PSID, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

/// NUL-terminated UTF-16.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string.
///
/// # Safety
/// `p` must point to a NUL-terminated UTF-16 string.
unsafe fn from_wide_ptr(p: *const u16) -> std::ffi::OsString {
    // SAFETY: the caller guarantees a terminating NUL.
    unsafe {
        let n = (0..).take_while(|&i| *p.add(i) != 0).count();
        std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n))
    }
}

/// The user this process runs as, from its token (not from environment variables, which the
/// parent process controls).
pub struct UserSid {
    /// A `TOKEN_USER` followed by the SID it points into. `u64` keeps it aligned for the cast.
    buf: Vec<u64>,
}

impl UserSid {
    pub fn current() -> Option<Self> {
        // SAFETY: the token is closed on every path; the buffer is sized by the first call and
        // is 8-byte aligned, as TOKEN_USER requires.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut len = 0u32;
            GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
            let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
            let ok = GetTokenInformation(
                token,
                TokenUser,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
                &mut len,
            );
            CloseHandle(token);
            (ok != 0).then_some(Self { buf })
        }
    }

    /// Valid while `self` lives.
    pub fn psid(&self) -> PSID {
        // SAFETY: `buf` holds a TOKEN_USER filled in by GetTokenInformation.
        unsafe { (*self.buf.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    /// Such as `S-1-5-21-…`.
    pub fn string(&self) -> Option<String> {
        // SAFETY: the SID is valid; the string is freed with LocalFree as documented.
        unsafe {
            let mut text: *mut u16 = std::ptr::null_mut();
            if ConvertSidToStringSidW(self.psid(), &mut text) == 0 {
                return None;
            }
            let s = from_wide_ptr(text).into_string().ok();
            LocalFree(text.cast());
            s
        }
    }
}

/// `C:\Windows\System32`, asked of the OS so a program of the same name elsewhere on the search
/// path (such as next to this executable) is never run instead.
pub fn system32() -> PathBuf {
    let mut buf = [0u16; 260];
    // SAFETY: the buffer length is passed in characters.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return PathBuf::from(r"C:\Windows\System32");
    }
    PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]))
}

/// `C:\Program Files`: only administrators can write there.
pub fn program_files() -> Option<PathBuf> {
    // SAFETY: the returned string is freed with CoTaskMemFree, also on failure, as documented.
    unsafe {
        let mut path: *mut u16 = std::ptr::null_mut();
        let hr = SHGetKnownFolderPath(
            &FOLDERID_ProgramFiles,
            KF_FLAG_DEFAULT as u32,
            std::ptr::null_mut(),
            &mut path,
        );
        let result = (hr >= 0 && !path.is_null()).then(|| PathBuf::from(from_wide_ptr(path)));
        CoTaskMemFree(path.cast());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_user_has_a_sid() {
        let sid = UserSid::current().expect("token user");
        let text = sid.string().expect("string SID");
        assert!(text.starts_with("S-1-"), "{text}");
        assert_eq!(UserSid::current().unwrap().string(), Some(text));
    }

    #[test]
    fn system_folders_are_absolute() {
        let sys = system32();
        assert!(
            sys.is_absolute() && sys.join("schtasks.exe").exists(),
            "{sys:?}"
        );
        let pf = program_files().expect("Program Files");
        assert!(pf.is_absolute() && pf.exists(), "{pf:?}");
    }

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("ab"), [97, 98, 0]);
    }
}
