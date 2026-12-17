use crate::c_strings::c_text;

pub fn request_notifications() {
    imp::request_notifications()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyError {
    Unavailable,
    Refused(String),
}

impl std::fmt::Display for NotifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotifyError::Unavailable => {
                f.write_str("notifications aren't available outside an app bundle")
            }
            NotifyError::Refused(reason) => write!(f, "macOS refused the notification: {reason}"),
        }
    }
}

impl NotifyError {
    fn check(code: i32, reason: String) -> Result<(), Self> {
        match code {
            1 => Ok(()),
            0 => Err(NotifyError::Unavailable),
            _ => Err(NotifyError::Refused(reason)),
        }
    }
}

pub fn notify(title: &str, body: &str) -> Result<(), NotifyError> {
    imp::notify(&c_text(title), &c_text(body))
}

pub fn notification_settings() -> Option<String> {
    imp::notification_settings()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationPermission {
    Unavailable,
    NotAsked,
    Denied,
    Allowed,
}

impl NotificationPermission {
    fn from_code(code: i32) -> Self {
        match code {
            0 => NotificationPermission::NotAsked,
            1 => NotificationPermission::Denied,
            2 => NotificationPermission::Allowed,
            _ => NotificationPermission::Unavailable,
        }
    }
}

pub fn notification_permission() -> NotificationPermission {
    NotificationPermission::from_code(imp::notification_status())
}

pub fn ask(id: &str, title: &str, body: &str) -> Result<(), NotifyError> {
    imp::ask(&c_text(id), &c_text(title), &c_text(body))
}

pub fn remove_notification(id: &str) {
    imp::remove_notification(&c_text(id))
}

type AnswerCallback = dyn Fn(&str, bool) + Send + Sync;

static ANSWERS: std::sync::Mutex<Option<(u64, std::sync::Arc<AnswerCallback>)>> =
    std::sync::Mutex::new(None);
static ANSWERS_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub struct NotificationAnswers {
    generation: u64,
}

impl NotificationAnswers {
    pub fn start(on_answer: impl Fn(&str, bool) + Send + Sync + 'static) -> Self {
        let generation = ANSWERS_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        *answers() = Some((generation, std::sync::Arc::new(on_answer)));
        imp::receive_answers();
        Self { generation }
    }
}

impl Drop for NotificationAnswers {
    fn drop(&mut self) {
        let mut answers = answers();
        if matches!(&*answers, Some((generation, _)) if *generation == self.generation) {
            *answers = None;
        }
    }
}

fn answers() -> std::sync::MutexGuard<'static, Option<(u64, std::sync::Arc<AnswerCallback>)>> {
    ANSWERS.lock().unwrap_or_else(|e| e.into_inner())
}

fn answered(id: &str, record: bool) {
    let callback = answers()
        .as_ref()
        .map(|(_, callback)| std::sync::Arc::clone(callback));
    if let Some(callback) = callback {
        callback(id, record);
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use crate::c_strings::text;
    use std::ffi::c_char;

    unsafe extern "C" {
        fn gc_notifications_request();
        fn gc_notification_post(
            title: *const c_char,
            body: *const c_char,
            error: *mut c_char,
            error_len: usize,
        ) -> i32;
        fn gc_notifications_on_answer(callback: unsafe extern "C" fn(*const c_char, i32));
        fn gc_notification_ask(
            identifier: *const c_char,
            title: *const c_char,
            body: *const c_char,
            error: *mut c_char,
            error_len: usize,
        ) -> i32;
        fn gc_notifications_describe(description: *mut c_char, description_len: usize) -> i32;
        fn gc_notification_remove(identifier: *const c_char);
        fn gc_notifications_status() -> i32;
    }

    pub fn request_notifications() {
        // SAFETY: the function takes no arguments and does not wait for an answer.
        unsafe { gc_notifications_request() }
    }

    pub fn notify(title: &std::ffi::CStr, body: &std::ffi::CStr) -> Result<(), NotifyError> {
        let mut error = [0u8; 512];
        // SAFETY: `title` and `body` are NUL-terminated strings that outlive the call,
        // and `error` is a live, writable buffer of `error.len()` bytes.
        let code = unsafe {
            gc_notification_post(
                title.as_ptr(),
                body.as_ptr(),
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        NotifyError::check(code, text(&error))
    }

    pub fn notification_settings() -> Option<String> {
        let mut description = [0u8; 512];
        // SAFETY: `description` is a live, writable buffer of `description.len()`
        // bytes.
        let code = unsafe {
            gc_notifications_describe(description.as_mut_ptr().cast(), description.len())
        };
        (code == 1).then(|| text(&description))
    }

    unsafe extern "C" fn answer_trampoline(identifier: *const c_char, record: i32) {
        if identifier.is_null() {
            return;
        }
        // SAFETY: `identifier` is not NULL, checked above. The native side passes the
        // `UTF8String` of the notification's identifier, a NUL-terminated string that
        // lives for the call, and the text is copied before the call returns.
        let id = unsafe { std::ffi::CStr::from_ptr(identifier) }.to_string_lossy();
        answered(&id, record == 1);
    }

    pub fn receive_answers() {
        static REGISTERED: std::sync::Once = std::sync::Once::new();
        // SAFETY: `answer_trampoline` has the `gc_notification_answer_callback`
        // signature, and it is a plain function that lives for the whole process.
        REGISTERED.call_once(|| unsafe { gc_notifications_on_answer(answer_trampoline) });
    }

    pub fn ask(
        id: &std::ffi::CStr,
        title: &std::ffi::CStr,
        body: &std::ffi::CStr,
    ) -> Result<(), NotifyError> {
        let mut error = [0u8; 512];
        // SAFETY: `id`, `title`, and `body` are NUL-terminated strings that outlive the
        // call, and `error` is a live, writable buffer of `error.len()` bytes.
        let code = unsafe {
            gc_notification_ask(
                id.as_ptr(),
                title.as_ptr(),
                body.as_ptr(),
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        NotifyError::check(code, text(&error))
    }

    pub fn remove_notification(id: &std::ffi::CStr) {
        // SAFETY: `id` is a NUL-terminated string that outlives the call.
        unsafe { gc_notification_remove(id.as_ptr()) }
    }

    pub fn notification_status() -> i32 {
        // SAFETY: the function takes no arguments and returns a status code.
        unsafe { gc_notifications_status() }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub fn request_notifications() {}

    pub fn notify(_title: &std::ffi::CStr, _body: &std::ffi::CStr) -> Result<(), NotifyError> {
        Err(NotifyError::Unavailable)
    }

    pub fn notification_settings() -> Option<String> {
        None
    }

    pub fn receive_answers() {}

    pub fn ask(
        _id: &std::ffi::CStr,
        _title: &std::ffi::CStr,
        _body: &std::ffi::CStr,
    ) -> Result<(), NotifyError> {
        Err(NotifyError::Unavailable)
    }

    pub fn remove_notification(_id: &std::ffi::CStr) {}

    pub fn notification_status() -> i32 {
        -1
    }
}

#[cfg(test)]
mod tests;
