pub fn hide_dock_icon() {
    imp::hide_dock_icon()
}

pub fn show_dock_icon() {
    imp::show_dock_icon()
}

pub fn set_app_icon(image: &[u8]) -> Result<(), String> {
    imp::set_app_icon(image)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginItem {
    Off,
    On,
    NeedsApproval,
    Unavailable,
}

impl LoginItem {
    fn from_code(code: i32) -> Self {
        match code {
            1 => LoginItem::On,
            2 => LoginItem::NeedsApproval,
            _ => LoginItem::Off,
        }
    }
}

pub fn login_item() -> LoginItem {
    imp::login_item()
}

pub fn set_login_item(enabled: bool) -> Result<(), String> {
    imp::set_login_item(enabled)
}

pub fn launched_as_login_item() -> bool {
    imp::launched_as_login_item()
}

pub fn mouse_button_down() -> bool {
    imp::mouse_button_down()
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use crate::c_strings::text;
    use std::ffi::c_char;

    unsafe extern "C" {
        fn gc_set_app_icon(image: *const u8, len: usize) -> i32;
        fn gc_hide_dock_icon();
        fn gc_show_dock_icon();
        fn gc_login_item_status() -> i32;
        fn gc_login_item_set(enabled: i32, error: *mut c_char, error_len: usize) -> i32;
        fn gc_launched_as_login_item() -> i32;
        fn gc_mouse_button_down() -> i32;
    }

    pub fn hide_dock_icon() {
        // SAFETY: the function takes no arguments. Its rule to run on the main
        // thread is an AppKit rule, not a memory rule, and `window.rs` meets it.
        unsafe { gc_hide_dock_icon() }
    }

    pub fn show_dock_icon() {
        // SAFETY: the function takes no arguments. Its rule to run on the main
        // thread is an AppKit rule, not a memory rule, and `window.rs` meets it.
        unsafe { gc_show_dock_icon() }
    }

    pub fn set_app_icon(image: &[u8]) -> Result<(), String> {
        // SAFETY: `image` holds `image.len()` bytes for the call, and the native side
        // copies them into an `NSData` before it returns.
        match unsafe { gc_set_app_icon(image.as_ptr(), image.len()) } {
            1 => Ok(()),
            _ => Err("the icon isn't a readable image".into()),
        }
    }

    pub fn login_item() -> LoginItem {
        // SAFETY: the function takes no arguments and returns a status code.
        LoginItem::from_code(unsafe { gc_login_item_status() })
    }

    pub fn set_login_item(enabled: bool) -> Result<(), String> {
        let mut error = [0u8; 512];
        // SAFETY: `error` is a live, writable buffer of `error.len()` bytes.
        if unsafe { gc_login_item_set(enabled.into(), error.as_mut_ptr().cast(), error.len()) } == 1
        {
            return Ok(());
        }
        Err(text(&error))
    }

    pub fn launched_as_login_item() -> bool {
        // SAFETY: the function takes no arguments and returns a status code.
        unsafe { gc_launched_as_login_item() == 1 }
    }

    pub fn mouse_button_down() -> bool {
        // SAFETY: the function takes no arguments and returns a status code.
        // `pressedMouseButtons` is safe to read from any thread.
        unsafe { gc_mouse_button_down() == 1 }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub fn hide_dock_icon() {}

    pub fn show_dock_icon() {}

    pub fn set_app_icon(_image: &[u8]) -> Result<(), String> {
        Ok(())
    }

    pub fn login_item() -> LoginItem {
        LoginItem::Unavailable
    }

    pub fn set_login_item(_enabled: bool) -> Result<(), String> {
        Err("opening at login isn't supported on this platform yet".into())
    }

    pub fn launched_as_login_item() -> bool {
        false
    }

    pub fn mouse_button_down() -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
