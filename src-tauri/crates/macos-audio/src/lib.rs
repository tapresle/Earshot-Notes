use std::ffi::{c_char, c_void};

mod accessibility;

pub use accessibility::{
    AxNode, TreeLimits, accessibility_trusted, app_version, manual_accessibility, parse_tree,
    request_accessibility, running_app_pid, set_manual_accessibility, window_tree,
};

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

#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    pub sample_rate: u32,
    pub tap_sample_rate: u32,
    pub channels: u16,
    pub device_name: String,
}

type Callback = Box<dyn FnMut(&[f32], u32) + Send>;

pub struct SystemAudioTap {
    handle: *mut c_void,
    callback: *mut Callback,
}

// SAFETY: the raw pointers are used only in `drop`. `callback` points to a boxed
// `Callback`, which is `Send`. `handle` is the native tap, and
// gc_system_audio_stop has no thread affinity: it stops the Core Audio device and
// waits on the tap's own serial queue, so any thread can call it.
unsafe impl Send for SystemAudioTap {}

impl SystemAudioTap {
    pub fn start(
        on_samples: impl FnMut(&[f32], u32) + Send + 'static,
    ) -> Result<(Self, Format), String> {
        imp::start(Box::new(on_samples))
    }
}

impl Drop for SystemAudioTap {
    fn drop(&mut self) {
        imp::stop(self.handle);
        // SAFETY: `self.callback` came from `Box::into_raw` in `imp::start` and is
        // freed only here. `imp::stop` has returned, and `audio_tap.h` promises that
        // the callback does not run after gc_system_audio_stop returns: it waits for
        // the tap's queue to drain with dispatch_sync.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

type ChangeCallback = Box<dyn Fn() + Send + Sync>;

pub struct OutputDeviceWatcher {
    handle: *mut c_void,
    callback: *mut ChangeCallback,
}

// SAFETY: the raw pointers are used only in `drop`. `callback` points to a boxed
// `ChangeCallback`, which is `Send` and `Sync`. `handle` is the native watcher,
// and gc_output_device_unwatch has no thread affinity: it removes the listener
// and waits on the watcher's own serial queue, so any thread can call it.
unsafe impl Send for OutputDeviceWatcher {}

impl OutputDeviceWatcher {
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        imp::watch(Box::new(on_change))
    }
}

impl Drop for OutputDeviceWatcher {
    fn drop(&mut self) {
        imp::unwatch(self.handle);
        // SAFETY: `self.callback` came from `Box::into_raw` in `imp::watch` and is
        // freed only here. `imp::unwatch` has returned, and `audio_tap.h` promises
        // that the callback does not run after gc_output_device_unwatch returns: it
        // waits for the watcher's queue to drain with dispatch_sync.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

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

fn c_text(text: &str) -> std::ffi::CString {
    std::ffi::CString::new(text.replace('\0', "")).unwrap_or_default()
}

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

    #[repr(C)]
    struct RawFormat {
        sample_rate: f64,
        tap_sample_rate: f64,
        channels: u32,
        device_name: [u8; 128],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawMicUser {
        pid: i32,
        bundle_id: [u8; 256],
        name: [u8; 128],
    }

    const MAX_MIC_USERS: usize = 64;

    type RawCallback = unsafe extern "C" fn(*mut c_void, *const f32, u32, u32, f64);

    unsafe extern "C" {
        fn gc_system_audio_start(
            callback: RawCallback,
            context: *mut c_void,
            format: *mut RawFormat,
            error: *mut c_char,
            error_len: usize,
        ) -> *mut c_void;
        fn gc_system_audio_stop(handle: *mut c_void);
        fn gc_output_device_watch(
            callback: unsafe extern "C" fn(*mut c_void),
            context: *mut c_void,
            error: *mut c_char,
            error_len: usize,
        ) -> *mut c_void;
        fn gc_output_device_unwatch(handle: *mut c_void);
        fn gc_mic_users(
            users: *mut RawMicUser,
            max: usize,
            error: *mut c_char,
            error_len: usize,
        ) -> i32;
        fn gc_process_app_name(pid: i32, name: *mut c_char, name_len: usize);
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
        fn gc_set_app_icon(image: *const u8, len: usize) -> i32;
        fn gc_hide_dock_icon();
        fn gc_show_dock_icon();
        fn gc_login_item_status() -> i32;
        fn gc_login_item_set(enabled: i32, error: *mut c_char, error_len: usize) -> i32;
        fn gc_launched_as_login_item() -> i32;
        fn gc_mic_authorization_status() -> i32;
        fn gc_mic_request_access() -> i32;
        fn gc_system_audio_authorization_status() -> i32;
        fn gc_system_audio_request_access() -> i32;
    }

    unsafe extern "C" fn trampoline(
        context: *mut c_void,
        samples: *const f32,
        frames: u32,
        channels: u32,
        sample_rate: f64,
    ) {
        if samples.is_null() || frames == 0 {
            return;
        }
        // SAFETY: `context` is the `*mut Callback` that `start` passed to
        // gc_system_audio_start, and `SystemAudioTap::drop` frees it only after the
        // tap stops. The native side calls this only from the tap's serial queue, so
        // this `&mut` is the only reference to the callback while it lives.
        let callback = unsafe { &mut *(context as *mut Callback) };
        // SAFETY: `samples` is not NULL, checked above, and `audio_tap.h` says it
        // holds `frames * channels` interleaved floats for the duration of the call.
        let samples =
            unsafe { std::slice::from_raw_parts(samples, frames as usize * channels as usize) };
        callback(samples, sample_rate.round() as u32);
    }

    pub fn start(callback: Callback) -> Result<(SystemAudioTap, Format), String> {
        let callback = Box::into_raw(Box::new(callback));
        let mut format = RawFormat {
            sample_rate: 0.0,
            tap_sample_rate: 0.0,
            channels: 0,
            device_name: [0; 128],
        };
        let mut error = [0u8; 512];
        // SAFETY: `trampoline` has the `gc_audio_callback` signature, and `callback`
        // stays allocated until the tap stops (see `SystemAudioTap::drop`). `format`
        // and `error` are live, writable buffers, and `error.len()` is the size of
        // `error`.
        let handle = unsafe {
            gc_system_audio_start(
                trampoline,
                callback.cast(),
                &mut format,
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        if handle.is_null() {
            // SAFETY: `callback` came from `Box::into_raw` above, and the start failed,
            // so no tap exists to call it.
            drop(unsafe { Box::from_raw(callback) });
            return Err(text(&error));
        }
        Ok((
            SystemAudioTap { handle, callback },
            Format {
                sample_rate: format.sample_rate.round() as u32,
                tap_sample_rate: format.tap_sample_rate.round() as u32,
                channels: format.channels as u16,
                device_name: text(&format.device_name),
            },
        ))
    }

    pub fn stop(handle: *mut c_void) {
        // SAFETY: `handle` is the tap from gc_system_audio_start, and only
        // `SystemAudioTap::drop` calls this, once.
        unsafe { gc_system_audio_stop(handle) };
    }

    unsafe extern "C" fn change_trampoline(context: *mut c_void) {
        // SAFETY: `context` is the `*mut ChangeCallback` that `watch` passed to
        // gc_output_device_watch, and `OutputDeviceWatcher::drop` frees it only
        // after the watcher stops. The reference is shared, and the callback is
        // `Sync`.
        let callback = unsafe { &*(context as *const ChangeCallback) };
        callback();
    }

    pub fn watch(callback: ChangeCallback) -> Result<OutputDeviceWatcher, String> {
        let callback = Box::into_raw(Box::new(callback));
        let mut error = [0u8; 512];
        // SAFETY: `change_trampoline` has the `gc_device_change_callback` signature,
        // and `callback` stays allocated until the watcher stops (see
        // `OutputDeviceWatcher::drop`). `error` is a live, writable buffer of
        // `error.len()` bytes.
        let handle = unsafe {
            gc_output_device_watch(
                change_trampoline,
                callback.cast(),
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        if handle.is_null() {
            // SAFETY: `callback` came from `Box::into_raw` above, and the watch failed,
            // so no watcher exists to call it.
            drop(unsafe { Box::from_raw(callback) });
            return Err(text(&error));
        }
        Ok(OutputDeviceWatcher { handle, callback })
    }

    pub fn unwatch(handle: *mut c_void) {
        // SAFETY: `handle` is the watcher from gc_output_device_watch, and only
        // `OutputDeviceWatcher::drop` calls this, once.
        unsafe { gc_output_device_unwatch(handle) };
    }

    pub(super) fn text(buffer: &[u8]) -> String {
        match std::ffi::CStr::from_bytes_until_nul(buffer) {
            Ok(text) => text.to_string_lossy().into_owned(),
            Err(_) => String::from_utf8_lossy(buffer).into_owned(),
        }
    }

    pub(super) fn written<T>(buffer: &[T], count: i32) -> &[T] {
        let count = usize::try_from(count).unwrap_or(0);
        &buffer[..count.min(buffer.len())]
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

    pub fn start(_callback: Callback) -> Result<(SystemAudioTap, Format), String> {
        Err("system audio capture isn't supported on this platform yet".into())
    }

    pub fn stop(_handle: *mut c_void) {}

    pub fn watch(_callback: ChangeCallback) -> Result<OutputDeviceWatcher, String> {
        Err("watching the output device isn't supported on this platform yet".into())
    }

    pub fn unwatch(_handle: *mut c_void) {}

    pub fn process_app_name(_pid: i32) -> String {
        String::new()
    }

    pub fn mic_users() -> Result<Vec<MicUser>, String> {
        Err("listing the apps using the microphone isn't supported on this platform yet".into())
    }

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
mod tests {
    use super::*;

    #[test]
    fn reads_microphone_permission_without_prompting() {
        let _ = mic_permission();
    }

    #[test]
    fn reads_system_audio_permission_without_prompting() {
        assert!(
            system_audio_permission().is_some(),
            "TCC preflight is unavailable"
        );
    }

    #[test]
    fn watches_and_stops_watching_the_output_device() {
        let watcher = OutputDeviceWatcher::start(|| {}).unwrap();
        drop(watcher);
    }

    #[test]
    fn lists_the_apps_using_the_microphone_without_this_one() {
        let users = mic_users().unwrap();
        assert!(users.iter().all(|u| u.pid != std::process::id() as i32));
    }

    #[test]
    fn notifies_nothing_outside_an_app_bundle_instead_of_crashing() {
        request_notifications();
        assert_eq!(
            notify("Recording Zoom call", "body"),
            Err(NotifyError::Unavailable)
        );
        assert_eq!(notification_settings(), None);
    }

    struct FakeProcess {
        root: std::path::PathBuf,
        child: std::process::Child,
    }

    impl FakeProcess {
        fn start(relative: &str) -> Self {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "macos-audio-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let executable = root.join(relative);
            std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
            std::fs::copy("/bin/sleep", &executable).unwrap();
            let child = std::process::Command::new(&executable)
                .arg("30")
                .spawn()
                .unwrap();
            Self { root, child }
        }

        fn pid(&self) -> i32 {
            self.child.id() as i32
        }
    }

    impl Drop for FakeProcess {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn names_a_helper_after_the_app_it_is_bundled_in() {
        let helper = FakeProcess::start(
            "Fake.app/Contents/Frameworks/Fake Helper.app/Contents/MacOS/Fake Helper",
        );
        assert_eq!(process_app_name(helper.pid()), "Fake");
    }

    #[test]
    fn names_a_process_outside_any_app_after_its_executable() {
        let tool = FakeProcess::start("bin/fake-tool");
        assert_eq!(process_app_name(tool.pid()), "fake-tool");
    }

    #[test]
    fn names_a_process_that_is_gone_as_nothing() {
        assert_eq!(process_app_name(i32::MAX), "");
    }

    #[test]
    fn asks_nothing_outside_an_app_bundle_instead_of_crashing() {
        assert_eq!(
            ask("call-1", "Record this Zoom call?", "body"),
            Err(NotifyError::Unavailable)
        );
        remove_notification("call-1");
        assert_eq!(
            notification_permission(),
            NotificationPermission::Unavailable
        );
    }

    #[test]
    fn decodes_whether_macos_took_a_notification() {
        assert_eq!(NotifyError::check(1, String::new()), Ok(()));
        assert_eq!(
            NotifyError::check(0, String::new()),
            Err(NotifyError::Unavailable)
        );
        let refused = NotifyError::check(-1, "Notifications are not allowed".into());
        assert_eq!(
            refused,
            Err(NotifyError::Refused("Notifications are not allowed".into()))
        );
        assert_eq!(
            refused.unwrap_err().to_string(),
            "macOS refused the notification: Notifications are not allowed"
        );
    }

    #[test]
    fn decodes_notification_permission_codes() {
        assert_eq!(
            NotificationPermission::from_code(-1),
            NotificationPermission::Unavailable
        );
        assert_eq!(
            NotificationPermission::from_code(0),
            NotificationPermission::NotAsked
        );
        assert_eq!(
            NotificationPermission::from_code(1),
            NotificationPermission::Denied
        );
        assert_eq!(
            NotificationPermission::from_code(2),
            NotificationPermission::Allowed
        );
    }

    #[test]
    fn answers_reach_only_the_current_receiver() {
        use std::sync::{Arc, Mutex};
        let got = Arc::new(Mutex::new(Vec::new()));
        let receiver = |name: &'static str| {
            let got = Arc::clone(&got);
            move |id: &str, record: bool| got.lock().unwrap().push(format!("{name} {id} {record}"))
        };

        let first = NotificationAnswers::start(receiver("first"));
        answered("call-1", true);
        let second = NotificationAnswers::start(receiver("second"));
        answered("call-2", false);
        drop(first);
        answered("call-3", true);
        drop(second);
        answered("call-4", true);

        assert_eq!(
            *got.lock().unwrap(),
            [
                "first call-1 true",
                "second call-2 false",
                "second call-3 true"
            ]
        );
    }

    #[test]
    fn reads_a_c_string_up_to_its_nul() {
        assert_eq!(imp::text(b"Zoom\0stale"), "Zoom");
        assert_eq!(imp::text(&[0; 8]), "");
    }

    #[test]
    fn reads_a_full_buffer_without_a_nul_instead_of_reading_past_it() {
        assert_eq!(imp::text(b"Zoom"), "Zoom");
    }

    #[test]
    fn keeps_only_the_entries_that_fit_the_buffer() {
        let buffer = [1, 2, 3];
        assert_eq!(imp::written(&buffer, 2), [1, 2]);
        assert_eq!(imp::written(&buffer, 3), [1, 2, 3]);
        assert_eq!(imp::written(&buffer, 64), [1, 2, 3]);
        assert_eq!(imp::written(&buffer, -1), [0; 0]);
    }

    #[test]
    fn drops_the_nuls_a_c_string_cannot_hold() {
        assert_eq!(c_text("Zo\0om").to_str().unwrap(), "Zoom");
    }

    #[test]
    fn reads_the_login_item_status_without_changing_it() {
        let _ = login_item();
        assert!(!launched_as_login_item());
    }

    #[test]
    fn decodes_login_item_status_codes() {
        assert_eq!(LoginItem::from_code(0), LoginItem::Off);
        assert_eq!(LoginItem::from_code(1), LoginItem::On);
        assert_eq!(LoginItem::from_code(2), LoginItem::NeedsApproval);
        assert_eq!(LoginItem::from_code(3), LoginItem::Off);
    }

    #[test]
    fn decodes_native_status_codes() {
        assert_eq!(Permission::from_code(0), Permission::NotDetermined);
        assert_eq!(Permission::from_code(1), Permission::Restricted);
        assert_eq!(Permission::from_code(2), Permission::Denied);
        assert_eq!(Permission::from_code(3), Permission::Authorized);
        assert_eq!(Permission::from_code(99), Permission::NotDetermined);
    }
}
