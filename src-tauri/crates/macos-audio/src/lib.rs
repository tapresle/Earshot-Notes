//! macOS system audio capture (Core Audio process taps), microphone and
//! system audio recording permissions, and opening at login.
//!
//! On other platforms every function reports that the feature is unsupported.

use std::ffi::{c_char, c_void};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    NotDetermined,
    Restricted,
    Denied,
    Authorized,
}

impl Permission {
    /// Decodes the native status codes, which follow `AVAuthorizationStatus`.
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
    /// The capture device's rate when capture started. Each buffer carries the
    /// current rate, which can differ from this one later.
    pub sample_rate: u32,
    /// The rate the tap's format reports. For diagnostics only.
    pub tap_sample_rate: u32,
    pub channels: u16,
    /// The output device being captured.
    pub device_name: String,
}

type Callback = Box<dyn FnMut(&[f32], u32) + Send>;

/// A running system audio capture. Dropping it stops the capture; after drop
/// returns, the callback has finished its last call.
pub struct SystemAudioTap {
    handle: *mut c_void,
    // Owned here and freed only after the native side has stopped calling it.
    callback: *mut Callback,
}

// The handle is only touched in `drop`, and the native side serializes its callbacks.
unsafe impl Send for SystemAudioTap {}

impl SystemAudioTap {
    /// Starts capturing everything the system plays except this app.
    /// `on_samples` receives interleaved samples and the rate they were captured
    /// at on a real-time thread, and must not block.
    pub fn start(
        on_samples: impl FnMut(&[f32], u32) + Send + 'static,
    ) -> Result<(Self, Format), String> {
        imp::start(Box::new(on_samples))
    }
}

impl Drop for SystemAudioTap {
    fn drop(&mut self) {
        imp::stop(self.handle);
        // SAFETY: the native side has stopped and drained its callback queue.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

type ChangeCallback = Box<dyn Fn() + Send + Sync>;

/// Watches the default output device, the one calls play through. Dropping it
/// stops watching; after drop returns, the callback has finished its last call.
pub struct OutputDeviceWatcher {
    handle: *mut c_void,
    // Owned here and freed only after the native side has stopped calling it.
    callback: *mut ChangeCallback,
}

// The handle is only touched in `drop`, and the native side serializes its callbacks.
unsafe impl Send for OutputDeviceWatcher {}

impl OutputDeviceWatcher {
    /// Calls `on_change` on a background thread each time the default output
    /// device changes. `on_change` must not block.
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        imp::watch(Box::new(on_change))
    }
}

impl Drop for OutputDeviceWatcher {
    fn drop(&mut self) {
        imp::unwatch(self.handle);
        // SAFETY: the native side has stopped and drained its callback queue.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

/// A process using microphone input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicUser {
    pub pid: i32,
    /// The bundle identifier, or empty.
    pub bundle_id: String,
    /// The app to name it by, such as "Zoom", or empty. A helper inside
    /// another app, such as a browser's audio service, is named after that app.
    pub name: String,
}

/// The processes using microphone input now.
pub fn mic_users() -> Result<Vec<MicUser>, String> {
    imp::mic_users()
}

/// The app to name a process by, such as "Zoom", or empty when there's none.
/// A helper inside another app, such as a browser's audio service, is named
/// after that app.
pub fn process_app_name(pid: i32) -> String {
    imp::process_app_name(pid)
}

/// Watches which processes use microphone input. Dropping it stops watching;
/// after drop returns, the callback has finished its last call.
pub struct MicUsersWatcher {
    handle: *mut c_void,
    // Owned here and freed only after the native side has stopped calling it.
    callback: *mut ChangeCallback,
}

// The handle is only touched in `drop`, and the native side serializes its callbacks.
unsafe impl Send for MicUsersWatcher {}

impl MicUsersWatcher {
    /// Calls `on_change` on a background thread whenever the processes using
    /// microphone input may have changed. `on_change` must not block.
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        imp::watch_mic_users(Box::new(on_change))
    }
}

impl Drop for MicUsersWatcher {
    fn drop(&mut self) {
        imp::unwatch_mic_users(self.handle);
        // SAFETY: the native side has stopped and drained its callback queue.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

/// Asks for permission to show notifications if it hasn't been asked before,
/// without waiting for the answer. Does nothing outside an app bundle.
pub fn request_notifications() {
    imp::request_notifications()
}

/// Why macOS didn't take a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyError {
    /// Outside an app bundle, where notifications aren't available.
    Unavailable,
    /// macOS refused it, or didn't answer in time, for this reason.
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
    /// Decodes a native result: 1 accepted, 0 unavailable, else refused.
    fn check(code: i32, reason: String) -> Result<(), Self> {
        match code {
            1 => Ok(()),
            0 => Err(NotifyError::Unavailable),
            _ => Err(NotifyError::Refused(reason)),
        }
    }
}

/// Shows a notification, waiting up to 2 seconds for macOS to accept it.
/// Accepted isn't the same as shown: macOS settings or Focus can still hide it.
pub fn notify(title: &str, body: &str) -> Result<(), NotifyError> {
    imp::notify(&c_text(title), &c_text(body))
}

/// A one-line description of the app's notification settings, such as its
/// permission and alert style, or `None` when macOS can't say, as outside an
/// app bundle. Waits up to 2 seconds, so don't call it on the main thread.
pub fn notification_settings() -> Option<String> {
    imp::notification_settings()
}

/// Whether the app may show notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationPermission {
    /// Outside an app bundle, or macOS didn't answer in time.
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

/// Whether the app may show notifications. Waits up to 2 seconds for macOS,
/// so don't call it on the main thread.
pub fn notification_permission() -> NotificationPermission {
    NotificationPermission::from_code(imp::notification_status())
}

/// Shows a notification with **Record** and **Not now** buttons under this
/// identifier; [`NotificationAnswers`] receives the answer. Waits for macOS to
/// accept it, as [`notify`] does.
pub fn ask(id: &str, title: &str, body: &str) -> Result<(), NotifyError> {
    imp::ask(&c_text(id), &c_text(title), &c_text(body))
}

/// Removes the notification with this identifier, whether or not it's showing.
pub fn remove_notification(id: &str) {
    imp::remove_notification(&c_text(id))
}

type AnswerCallback = dyn Fn(&str, bool) + Send + Sync;

/// The handler for answers, with the generation of the [`NotificationAnswers`]
/// that set it.
static ANSWERS: std::sync::Mutex<Option<(u64, std::sync::Arc<AnswerCallback>)>> =
    std::sync::Mutex::new(None);
static ANSWERS_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Receives the answers to [`ask`]. There's one receiver at a time: starting a
/// new one replaces the last. Dropping it stops answers reaching its callback.
pub struct NotificationAnswers {
    generation: u64,
}

impl NotificationAnswers {
    /// Calls `on_answer` with a question's identifier and true for **Record**
    /// or false for **Not now**, on any thread. `on_answer` must not block.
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

/// Passes an answer to the current receiver, if there is one.
fn answered(id: &str, record: bool) {
    // Cloned so the callback runs without the lock held.
    let callback = answers()
        .as_ref()
        .map(|(_, callback)| std::sync::Arc::clone(callback));
    if let Some(callback) = callback {
        callback(id, record);
    }
}

/// The text as a C string, without the NULs a C string can't hold.
fn c_text(text: &str) -> std::ffi::CString {
    std::ffi::CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// Hides the Dock icon after the app steps aside, the way menu bar apps do,
/// so macOS doesn't redraw the whole menu bar. Call on the main thread.
pub fn hide_dock_icon() {
    imp::hide_dock_icon()
}

/// Shows the Dock icon again, cancelling a pending hide. Call on the main thread.
pub fn show_dock_icon() {
    imp::show_dock_icon()
}

/// Sets the Dock icon from image data such as a PNG. Only development builds
/// need this: a bundled app's icon comes from its bundle.
pub fn set_app_icon(image: &[u8]) -> Result<(), String> {
    imp::set_app_icon(image)
}

/// Whether the app opens at login, from macOS's own record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginItem {
    Off,
    On,
    /// Turned on, but waiting for approval in System Settings > General > Login Items.
    NeedsApproval,
    /// This platform has no login items.
    Unavailable,
}

impl LoginItem {
    /// Decodes `SMAppServiceStatus`. `notFound` (3) counts as off: macOS
    /// reports it for an installed app that has never registered, and only
    /// registering changes it. Where registering can't work, such as a
    /// development build, `set_login_item` returns macOS's reason.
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

/// Turns opening at login on or off.
pub fn set_login_item(enabled: bool) -> Result<(), String> {
    imp::set_login_item(enabled)
}

/// Whether macOS opened the app as a login item. Only meaningful while the app
/// is finishing launching, such as during Tauri's setup.
pub fn launched_as_login_item() -> bool {
    imp::launched_as_login_item()
}

pub fn mic_permission() -> Permission {
    imp::mic_permission()
}

/// Prompts for microphone access if needed and waits for the answer.
/// Blocks, so never call it on the UI thread.
pub fn request_mic_access() -> bool {
    imp::request_mic_access()
}

/// System audio recording permission, or `None` when macOS doesn't let the app
/// check (the private API it relies on is unavailable).
pub fn system_audio_permission() -> Option<Permission> {
    imp::system_audio_permission()
}

/// Prompts for system audio recording access if needed and waits for the
/// answer. Returns `None` when macOS doesn't let the app ask directly. Blocks,
/// so never call it on the UI thread.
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
        device_name: [c_char; 128],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawMicUser {
        pid: i32,
        bundle_id: [c_char; 256],
        name: [c_char; 128],
    }

    /// More processes than ever hold the microphone at once.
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
        fn gc_mic_users_watch(
            callback: unsafe extern "C" fn(*mut c_void),
            context: *mut c_void,
            error: *mut c_char,
            error_len: usize,
        ) -> *mut c_void;
        fn gc_mic_users_unwatch(handle: *mut c_void);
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
        // SAFETY: `context` is the `*mut Callback` passed to start, alive until stop
        // returns, and the native side never calls this concurrently. `samples` holds
        // `frames * channels` floats for the duration of the call.
        let callback = unsafe { &mut *(context as *mut Callback) };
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
        let mut error = [0 as c_char; 512];
        let handle = unsafe {
            gc_system_audio_start(
                trampoline,
                callback.cast(),
                &mut format,
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if handle.is_null() {
            drop(unsafe { Box::from_raw(callback) });
            let message = unsafe { std::ffi::CStr::from_ptr(error.as_ptr()) };
            return Err(message.to_string_lossy().into_owned());
        }
        Ok((
            SystemAudioTap { handle, callback },
            Format {
                sample_rate: format.sample_rate.round() as u32,
                tap_sample_rate: format.tap_sample_rate.round() as u32,
                channels: format.channels as u16,
                // SAFETY: the native side writes a NUL-terminated string, and the
                // buffer starts zeroed in case it writes nothing.
                device_name: unsafe { std::ffi::CStr::from_ptr(format.device_name.as_ptr()) }
                    .to_string_lossy()
                    .into_owned(),
            },
        ))
    }

    pub fn stop(handle: *mut c_void) {
        unsafe { gc_system_audio_stop(handle) };
    }

    unsafe extern "C" fn change_trampoline(context: *mut c_void) {
        // SAFETY: `context` is the `*mut ChangeCallback` passed to watch, alive until
        // unwatch returns, and the native side never calls this concurrently.
        let callback = unsafe { &*(context as *const ChangeCallback) };
        callback();
    }

    pub fn watch(callback: ChangeCallback) -> Result<OutputDeviceWatcher, String> {
        let callback = Box::into_raw(Box::new(callback));
        let mut error = [0 as c_char; 512];
        let handle = unsafe {
            gc_output_device_watch(
                change_trampoline,
                callback.cast(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if handle.is_null() {
            drop(unsafe { Box::from_raw(callback) });
            let message = unsafe { std::ffi::CStr::from_ptr(error.as_ptr()) };
            return Err(message.to_string_lossy().into_owned());
        }
        Ok(OutputDeviceWatcher { handle, callback })
    }

    pub fn unwatch(handle: *mut c_void) {
        unsafe { gc_output_device_unwatch(handle) };
    }

    fn text(raw: &[c_char]) -> String {
        // SAFETY: the native side writes NUL-terminated strings with strlcpy.
        unsafe { std::ffi::CStr::from_ptr(raw.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn process_app_name(pid: i32) -> String {
        let mut name = [0 as c_char; 128];
        unsafe { gc_process_app_name(pid, name.as_mut_ptr(), name.len()) };
        text(&name)
    }

    pub fn mic_users() -> Result<Vec<MicUser>, String> {
        let empty = RawMicUser {
            pid: 0,
            bundle_id: [0; 256],
            name: [0; 128],
        };
        let mut raw = vec![empty; MAX_MIC_USERS];
        let mut error = [0 as c_char; 512];
        let count =
            unsafe { gc_mic_users(raw.as_mut_ptr(), raw.len(), error.as_mut_ptr(), error.len()) };
        if count < 0 {
            return Err(text(&error));
        }
        Ok(raw[..count as usize]
            .iter()
            .map(|user| MicUser {
                pid: user.pid,
                bundle_id: text(&user.bundle_id),
                name: text(&user.name),
            })
            .collect())
    }

    pub fn watch_mic_users(callback: ChangeCallback) -> Result<MicUsersWatcher, String> {
        let callback = Box::into_raw(Box::new(callback));
        let mut error = [0 as c_char; 512];
        let handle = unsafe {
            gc_mic_users_watch(
                change_trampoline,
                callback.cast(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if handle.is_null() {
            drop(unsafe { Box::from_raw(callback) });
            return Err(text(&error));
        }
        Ok(MicUsersWatcher { handle, callback })
    }

    pub fn unwatch_mic_users(handle: *mut c_void) {
        unsafe { gc_mic_users_unwatch(handle) };
    }

    pub fn request_notifications() {
        unsafe { gc_notifications_request() }
    }

    pub fn notify(title: &std::ffi::CStr, body: &std::ffi::CStr) -> Result<(), NotifyError> {
        let mut error = [0 as c_char; 512];
        let code = unsafe {
            gc_notification_post(
                title.as_ptr(),
                body.as_ptr(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        NotifyError::check(code, text(&error))
    }

    pub fn notification_settings() -> Option<String> {
        let mut description = [0 as c_char; 512];
        let code =
            unsafe { gc_notifications_describe(description.as_mut_ptr(), description.len()) };
        (code == 1).then(|| text(&description))
    }

    unsafe extern "C" fn answer_trampoline(identifier: *const c_char, record: i32) {
        if identifier.is_null() {
            return;
        }
        // SAFETY: the native side passes a NUL-terminated string that lives for the call.
        let id = unsafe { std::ffi::CStr::from_ptr(identifier) }.to_string_lossy();
        answered(&id, record == 1);
    }

    pub fn receive_answers() {
        static REGISTERED: std::sync::Once = std::sync::Once::new();
        REGISTERED.call_once(|| unsafe { gc_notifications_on_answer(answer_trampoline) });
    }

    pub fn ask(
        id: &std::ffi::CStr,
        title: &std::ffi::CStr,
        body: &std::ffi::CStr,
    ) -> Result<(), NotifyError> {
        let mut error = [0 as c_char; 512];
        let code = unsafe {
            gc_notification_ask(
                id.as_ptr(),
                title.as_ptr(),
                body.as_ptr(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        NotifyError::check(code, text(&error))
    }

    pub fn remove_notification(id: &std::ffi::CStr) {
        unsafe { gc_notification_remove(id.as_ptr()) }
    }

    pub fn notification_status() -> i32 {
        unsafe { gc_notifications_status() }
    }

    pub fn hide_dock_icon() {
        unsafe { gc_hide_dock_icon() }
    }

    pub fn show_dock_icon() {
        unsafe { gc_show_dock_icon() }
    }

    pub fn set_app_icon(image: &[u8]) -> Result<(), String> {
        match unsafe { gc_set_app_icon(image.as_ptr(), image.len()) } {
            1 => Ok(()),
            _ => Err("the icon isn't a readable image".into()),
        }
    }

    pub fn login_item() -> LoginItem {
        LoginItem::from_code(unsafe { gc_login_item_status() })
    }

    pub fn set_login_item(enabled: bool) -> Result<(), String> {
        let mut error = [0 as c_char; 512];
        if unsafe { gc_login_item_set(enabled.into(), error.as_mut_ptr(), error.len()) } == 1 {
            return Ok(());
        }
        // SAFETY: the native side writes a NUL-terminated message into the zeroed buffer.
        let message = unsafe { std::ffi::CStr::from_ptr(error.as_ptr()) };
        Err(message.to_string_lossy().into_owned())
    }

    pub fn launched_as_login_item() -> bool {
        unsafe { gc_launched_as_login_item() == 1 }
    }

    pub fn mic_permission() -> Permission {
        Permission::from_code(unsafe { gc_mic_authorization_status() })
    }

    pub fn request_mic_access() -> bool {
        unsafe { gc_mic_request_access() == 1 }
    }

    pub fn system_audio_permission() -> Option<Permission> {
        match unsafe { gc_system_audio_authorization_status() } {
            -1 => None,
            code => Some(Permission::from_code(code)),
        }
    }

    pub fn request_system_audio_access() -> Option<bool> {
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

    pub fn watch_mic_users(_callback: ChangeCallback) -> Result<MicUsersWatcher, String> {
        Err("watching the apps using the microphone isn't supported on this platform yet".into())
    }

    pub fn unwatch_mic_users(_handle: *mut c_void) {}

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
        // Any status is valid; this proves the native library links and runs.
        let _ = mic_permission();
    }

    #[test]
    fn reads_system_audio_permission_without_prompting() {
        // On current macOS the private TCC API resolves, so a status comes back.
        // Any status is valid; this proves the lookup links and doesn't crash.
        assert!(
            system_audio_permission().is_some(),
            "TCC preflight is unavailable"
        );
    }

    #[test]
    fn watches_and_stops_watching_the_output_device() {
        // No device changes during the test; this proves the listener installs and
        // that dropping it returns, so the callback can be freed safely.
        let watcher = OutputDeviceWatcher::start(|| {}).unwrap();
        drop(watcher);
    }

    #[test]
    fn lists_the_apps_using_the_microphone_without_this_one() {
        // The test opens no microphone, so it never appears in the list.
        let users = mic_users().unwrap();
        assert!(users.iter().all(|u| u.pid != std::process::id() as i32));
    }

    #[test]
    fn watches_and_stops_watching_the_apps_using_the_microphone() {
        // As with the output device, this proves the listeners install and
        // that dropping the watcher returns.
        let watcher = MicUsersWatcher::start(|| {}).unwrap();
        drop(watcher);
    }

    #[test]
    fn notifies_nothing_outside_an_app_bundle_instead_of_crashing() {
        // A test binary isn't an app bundle, where the notification center
        // would abort the process.
        request_notifications();
        assert_eq!(
            notify("Recording Zoom call", "body"),
            Err(NotifyError::Unavailable)
        );
        assert_eq!(notification_settings(), None);
    }

    /// A running copy of `sleep` at `relative` inside a fresh folder, killed
    /// and removed on drop.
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
        // Electron and Chromium start helpers like this directly, so Launch
        // Services doesn't know them as apps.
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
        // One test, since the receiver is process-wide.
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
        // Dropping the replaced receiver leaves the newer one in place.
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
    fn drops_the_nuls_a_c_string_cannot_hold() {
        assert_eq!(c_text("Zo\0om").to_str().unwrap(), "Zoom");
    }

    #[test]
    fn reads_the_login_item_status_without_changing_it() {
        // A test binary isn't an app bundle, so macOS can't register it; this
        // proves the call links and runs.
        let _ = login_item();
        assert!(!launched_as_login_item());
    }

    #[test]
    fn decodes_login_item_status_codes() {
        assert_eq!(LoginItem::from_code(0), LoginItem::Off);
        assert_eq!(LoginItem::from_code(1), LoginItem::On);
        assert_eq!(LoginItem::from_code(2), LoginItem::NeedsApproval);
        // notFound: an installed app that has never registered reports this.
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
