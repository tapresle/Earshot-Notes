const NOT_FOUND: i32 = -25300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeychainError(pub i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerCheck {
    Confirmed,
    Declined,
    Unavailable,
}

#[derive(Debug, Clone)]
pub struct Keychain {
    group: String,
    service: String,
}

impl Keychain {
    pub fn new(group: String, service: String) -> Self {
        Self { group, service }
    }

    pub fn read<const LEN: usize>(
        &self,
        account: &str,
    ) -> Result<Option<[u8; LEN]>, KeychainError> {
        let mut key = [0; LEN];
        found(imp::read(&self.group, &self.service, account, &mut key))
            .map(|found| found.then_some(key))
    }

    pub fn save(&self, account: &str, key: &[u8]) -> Result<(), KeychainError> {
        match imp::save(&self.group, &self.service, account, key) {
            0 => Ok(()),
            status => Err(KeychainError(status)),
        }
    }

    pub fn delete(&self, account: &str) -> Result<(), KeychainError> {
        found(imp::delete(&self.group, &self.service, account)).map(|_| ())
    }
}

fn found(status: i32) -> Result<bool, KeychainError> {
    match status {
        0 => Ok(true),
        NOT_FOUND => Ok(false),
        status => Err(KeychainError(status)),
    }
}

pub fn keychain_group() -> Option<String> {
    imp::group()
}

pub fn confirm_owner(reason: &str) -> OwnerCheck {
    match imp::confirm_owner(reason) {
        1 => OwnerCheck::Confirmed,
        0 => OwnerCheck::Declined,
        _ => OwnerCheck::Unavailable,
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CStr, CString, c_char};

    const BAD_PARAMETER: i32 = -50;

    unsafe extern "C" {
        fn gc_keychain_group(group: *mut c_char, group_len: usize) -> i32;
        fn gc_keychain_read(
            group: *const c_char,
            service: *const c_char,
            account: *const c_char,
            key: *mut u8,
            key_len: usize,
        ) -> i32;
        fn gc_keychain_save(
            group: *const c_char,
            service: *const c_char,
            account: *const c_char,
            key: *const u8,
            key_len: usize,
        ) -> i32;
        fn gc_keychain_delete(
            group: *const c_char,
            service: *const c_char,
            account: *const c_char,
        ) -> i32;
        fn gc_confirm_owner(reason: *const c_char) -> i32;
    }

    struct Names {
        group: CString,
        service: CString,
        account: CString,
    }

    fn names(group: &str, service: &str, account: &str) -> Option<Names> {
        Some(Names {
            group: CString::new(group).ok()?,
            service: CString::new(service).ok()?,
            account: CString::new(account).ok()?,
        })
    }

    pub fn group() -> Option<String> {
        let mut group = [0 as c_char; 256];
        // SAFETY: `group` is a live, writable buffer of `group.len()` bytes.
        if unsafe { gc_keychain_group(group.as_mut_ptr(), group.len()) } != 1 {
            return None;
        }
        // SAFETY: the native side returned 1, so strlcpy wrote a whole string that
        // ends with a NUL inside the buffer.
        let group = unsafe { CStr::from_ptr(group.as_ptr()) };
        Some(group.to_string_lossy().into_owned())
    }

    pub fn read(group: &str, service: &str, account: &str, key: &mut [u8]) -> i32 {
        let Some(names) = names(group, service, account) else {
            return BAD_PARAMETER;
        };
        // SAFETY: the names are NUL-terminated strings that outlive the call, and
        // `key` is a live, writable buffer of `key.len()` bytes.
        unsafe {
            gc_keychain_read(
                names.group.as_ptr(),
                names.service.as_ptr(),
                names.account.as_ptr(),
                key.as_mut_ptr(),
                key.len(),
            )
        }
    }

    pub fn save(group: &str, service: &str, account: &str, key: &[u8]) -> i32 {
        let Some(names) = names(group, service, account) else {
            return BAD_PARAMETER;
        };
        // SAFETY: the names are NUL-terminated strings, and `key` has `key.len()`
        // readable bytes. All of them outlive the call, which copies them.
        unsafe {
            gc_keychain_save(
                names.group.as_ptr(),
                names.service.as_ptr(),
                names.account.as_ptr(),
                key.as_ptr(),
                key.len(),
            )
        }
    }

    pub fn delete(group: &str, service: &str, account: &str) -> i32 {
        let Some(names) = names(group, service, account) else {
            return BAD_PARAMETER;
        };
        // SAFETY: the names are NUL-terminated strings that outlive the call.
        unsafe {
            gc_keychain_delete(
                names.group.as_ptr(),
                names.service.as_ptr(),
                names.account.as_ptr(),
            )
        }
    }

    pub fn confirm_owner(reason: &str) -> i32 {
        let Ok(reason) = CString::new(reason) else {
            return -1;
        };
        // SAFETY: `reason` is a NUL-terminated string that outlives the call,
        // because the call waits for the answer.
        unsafe { gc_confirm_owner(reason.as_ptr()) }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    const UNIMPLEMENTED: i32 = -4;

    pub fn group() -> Option<String> {
        None
    }

    pub fn read(_group: &str, _service: &str, _account: &str, _key: &mut [u8]) -> i32 {
        UNIMPLEMENTED
    }

    pub fn save(_group: &str, _service: &str, _account: &str, _key: &[u8]) -> i32 {
        UNIMPLEMENTED
    }

    pub fn delete(_group: &str, _service: &str, _account: &str) -> i32 {
        UNIMPLEMENTED
    }

    pub fn confirm_owner(_reason: &str) -> i32 {
        -1
    }
}

#[cfg(test)]
mod tests;
