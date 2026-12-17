#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicUser {
    pub pid: i32,
    pub bundle_id: String,
    pub name: String,
}

pub fn mic_users() -> Result<Vec<MicUser>, String> {
    imp::mic_users()
}

pub fn process_app_name(pid: i32) -> String {
    imp::process_app_name(pid)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use crate::c_strings::{text, written};
    use std::ffi::c_char;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawMicUser {
        pid: i32,
        bundle_id: [u8; 256],
        name: [u8; 128],
    }

    const MAX_MIC_USERS: usize = 64;

    unsafe extern "C" {
        fn gc_mic_users(
            users: *mut RawMicUser,
            max: usize,
            error: *mut c_char,
            error_len: usize,
        ) -> i32;
        fn gc_process_app_name(pid: i32, name: *mut c_char, name_len: usize);
    }

    pub fn process_app_name(pid: i32) -> String {
        let mut name = [0u8; 128];
        // SAFETY: `name` is a live, writable buffer of `name.len()` bytes.
        unsafe { gc_process_app_name(pid, name.as_mut_ptr().cast(), name.len()) };
        text(&name)
    }

    pub fn mic_users() -> Result<Vec<MicUser>, String> {
        let empty = RawMicUser {
            pid: 0,
            bundle_id: [0; 256],
            name: [0; 128],
        };
        let mut raw = vec![empty; MAX_MIC_USERS];
        let mut error = [0u8; 512];
        // SAFETY: `raw` holds `raw.len()` entries and `error` holds `error.len()`
        // bytes, both live and writable. The returned count is clamped to `raw` by
        // `written`.
        let count = unsafe {
            gc_mic_users(
                raw.as_mut_ptr(),
                raw.len(),
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        if count < 0 {
            return Err(text(&error));
        }
        Ok(written(&raw, count)
            .iter()
            .map(|user| MicUser {
                pid: user.pid,
                bundle_id: text(&user.bundle_id),
                name: text(&user.name),
            })
            .collect())
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub fn process_app_name(_pid: i32) -> String {
        String::new()
    }

    pub fn mic_users() -> Result<Vec<MicUser>, String> {
        Err("listing the apps using the microphone isn't supported on this platform yet".into())
    }
}

#[cfg(test)]
mod tests;
