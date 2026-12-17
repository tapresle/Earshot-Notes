#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    NotDetermined,
    Restricted,
    Denied,
    Authorized,
}

impl Permission {
    fn from_code(code: i32) -> Self {
        match code {
            1 => Permission::Restricted,
            2 => Permission::Denied,
            3 => Permission::Authorized,
            _ => Permission::NotDetermined,
        }
    }
}

pub fn mic_permission() -> Permission {
    imp::mic_permission()
}

pub fn request_mic_access() -> bool {
    imp::request_mic_access()
}

pub fn system_audio_permission() -> Option<Permission> {
    imp::system_audio_permission()
}

pub fn request_system_audio_access() -> Option<bool> {
    imp::request_system_audio_access()
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    unsafe extern "C" {
        fn gc_mic_authorization_status() -> i32;
        fn gc_mic_request_access() -> i32;
        fn gc_system_audio_authorization_status() -> i32;
        fn gc_system_audio_request_access() -> i32;
    }

    pub fn mic_permission() -> Permission {
        // SAFETY: the function takes no arguments and returns a status code.
        Permission::from_code(unsafe { gc_mic_authorization_status() })
    }

    pub fn request_mic_access() -> bool {
        // SAFETY: the function takes no arguments and returns a status code.
        unsafe { gc_mic_request_access() == 1 }
    }

    pub fn system_audio_permission() -> Option<Permission> {
        // SAFETY: the function takes no arguments and returns a status code.
        match unsafe { gc_system_audio_authorization_status() } {
            -1 => None,
            code => Some(Permission::from_code(code)),
        }
    }

    pub fn request_system_audio_access() -> Option<bool> {
        // SAFETY: the function takes no arguments and returns a status code.
        match unsafe { gc_system_audio_request_access() } {
            -1 => None,
            granted => Some(granted == 1),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub fn mic_permission() -> Permission {
        Permission::Authorized
    }

    pub fn request_mic_access() -> bool {
        true
    }

    pub fn system_audio_permission() -> Option<Permission> {
        None
    }

    pub fn request_system_audio_access() -> Option<bool> {
        None
    }
}

#[cfg(test)]
mod tests;
