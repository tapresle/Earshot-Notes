use std::ffi::c_void;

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

pub fn track_hover(window: *mut c_void, on_change: impl Fn(bool) + 'static) -> bool {
    imp::track_hover(window, Box::new(on_change))
}

type HoverHandler = Box<dyn Fn(bool)>;

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use crate::c_strings::text;
    use std::ffi::c_char;

    type HoverCallback = unsafe extern "C" fn(*mut c_void, i32);

    unsafe extern "C" {
        fn gc_set_app_icon(image: *const u8, len: usize) -> i32;
        fn gc_hide_dock_icon();
        fn gc_show_dock_icon();
        fn gc_login_item_status() -> i32;
        fn gc_login_item_set(enabled: i32, error: *mut c_char, error_len: usize) -> i32;
        fn gc_launched_as_login_item() -> i32;
        fn gc_mouse_button_down() -> i32;
        fn gc_track_hover(
            window: *mut c_void,
            callback: HoverCallback,
            context: *mut c_void,
        ) -> i32;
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

    pub fn track_hover(window: *mut c_void, on_change: HoverHandler) -> bool {
        let context = Box::into_raw(Box::new(on_change));
        // SAFETY: the native side uses `window` only when it is the pointer of an
        // open window, and it keeps `context` for the life of that window.
        let started = unsafe { gc_track_hover(window, hover_changed, context.cast()) } == 1;
        if !started {
            // SAFETY: tracking did not start, so the native side never kept
            // `context`, and `Box::into_raw` above made it.
            drop(unsafe { Box::from_raw(context) });
        }
        started
    }

    unsafe extern "C" fn hover_changed(context: *mut c_void, inside: i32) {
        // SAFETY: `context` is the `Box<HoverHandler>` from `track_hover`. Tracking
        // started, so it is never freed, and AppKit calls this on the main thread,
        // the thread that made it.
        let on_change = unsafe { &*context.cast::<HoverHandler>() };
        on_change(inside == 1);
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

    pub fn track_hover(_window: *mut c_void, _on_change: HoverHandler) -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
