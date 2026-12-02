# Audio capture: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/crates/macos-audio/native/audio_tap.m`

- `double sample_rate;`: Written by rate_listener and read by the IO block. Both run on `queue`, which is serial, so they never race.
- `if (t->queue) dispatch_sync(t->queue, ^{});`: Wait for any IO or rate block already queued so the callback never runs after stop.
- `AudioObjectID output = kAudioObjectUnknown;`: The default output device is where calls play. The default system output device is only where alert sounds play, and can be a different device.
- `Float64 device_rate = 0;`: Fall back to the tap's rate only if the device won't report its own.
- `dispatch_sync(w->queue, ^{});`: Wait for a notification already queued so the callback never runs after this returns.
- `static NSString *app_name(pid_t pid)`: The app a process belongs to. Browsers and Electron apps capture audio in a helper bundled inside the app and started directly, which Launch Services doesn't know as an app. So the name comes from the executable's path: the outermost .app in it, else the app Launch Services knows, else the executable's own name.
- `if (AudioObjectGetPropertyData(id, &kRunningInputAddress, 0, NULL, &size, &running) !=`: A process can exit between listing and reading; skip it.
- `AudioObjectRemovePropertyListenerBlock(gone.unsignedIntValue, &kRunningInputAddress,`: The object may already be gone, which removes its listeners anyway.
- `static NSString *const kAskCategory = @"earshot.ask";`: Notifications. UNUserNotificationCenter aborts the process when it isn't an app bundle, as in tests and unbundled development builds, so every call checks first.
- `static CFStringRef const kAudioCaptureService = CFSTR("kTCCServiceAudioCapture");`: The private TCC framework has the only API that checks and requests system audio recording permission. It's resolved at runtime so a future macOS that changes it degrades to "unknown" instead of failing to launch.
- `dispatch_block_t apply = ^{ NSApplication.sharedApplication.applicationIconImage = icon...`: AppKit must be used on the main thread.
- `static const NSTimeInterval kSettleAfterShow = 1.0;`: Showing the Dock icon finishes asynchronously, and hiding it again before that settles makes macOS redraw the whole menu bar. A hide this soon after a show waits until the interval has passed.
- `static NSUInteger dock_generation;`: Bumped by every show and hide, so a delayed hide that's been superseded does nothing.

### `src-tauri/crates/macos-audio/src/lib.rs`

- `pub sample_rate: u32,`: The capture device's rate when capture started. Each buffer carries the current rate, which can differ from this one later.
- `pub struct SystemAudioTap`: A running system audio capture. Dropping it stops the capture; after drop returns, the callback has finished its last call.
- `callback: *mut Callback,`: Owned here and freed only after the native side has stopped calling it.
- `unsafe impl Send for SystemAudioTap {}`: The handle is only touched in `drop`, and the native side serializes its callbacks.
- `pub fn start(`: Starts capturing everything the system plays except this app. `on_samples` receives interleaved samples and the rate they were captured at on a real-time thread, and must not block.
- `pub struct OutputDeviceWatcher`: Watches the default output device, the one calls play through. Dropping it stops watching; after drop returns, the callback has finished its last call.
- `pub fn notify(title: &str, body: &str) -> Result<(), NotifyError>`: Shows a notification, waiting up to 2 seconds for macOS to accept it. Accepted isn't the same as shown: macOS settings or Focus can still hide it.
- `pub fn notification_settings() -> Option<String>`: A one-line description of the app's notification settings, such as its permission and alert style, or `None` when macOS can't say, as outside an app bundle. Waits up to 2 seconds, so don't call it on the main thread.
- `pub fn notification_permission() -> NotificationPermission`: Whether the app may show notifications. Waits up to 2 seconds for macOS, so don't call it on the main thread.
- `pub struct NotificationAnswers`: Receives the answers to [`ask`]. There's one receiver at a time: starting a new one replaces the last. Dropping it stops answers reaching its callback.
- `let callback = answers()`: Cloned so the callback runs without the lock held.
- `pub fn hide_dock_icon()`: Hides the Dock icon after the app steps aside, the way menu bar apps do, so macOS doesn't redraw the whole menu bar. Call on the main thread.
- `pub fn set_app_icon(image: &[u8]) -> Result<(), String>`: Sets the Dock icon from image data such as a PNG. Only development builds need this: a bundled app's icon comes from its bundle.
- `fn from_code(code: i32) -> Self`: Decodes `SMAppServiceStatus`. `notFound` (3) counts as off: macOS reports it for an installed app that has never registered, and only registering changes it. Where registering can't work, such as a development build, `set_login_item` returns macOS's reason.
- `pub fn launched_as_login_item() -> bool`: Whether macOS opened the app as a login item. Only meaningful while the app is finishing launching, such as during Tauri's setup.
- `pub fn request_mic_access() -> bool`: Prompts for microphone access if needed and waits for the answer. Blocks, so never call it on the UI thread.
- `pub fn system_audio_permission() -> Option<Permission>`: System audio recording permission, or `None` when macOS doesn't let the app check (the private API it relies on is unavailable).
- `pub fn request_system_audio_access() -> Option<bool>`: Prompts for system audio recording access if needed and waits for the answer. Returns `None` when macOS doesn't let the app ask directly. Blocks, so never call it on the UI thread.
- `let _ = mic_permission();`: Any status is valid; this proves the native library links and runs.
- `assert!(`: On current macOS the private TCC API resolves, so a status comes back. Any status is valid; this proves the lookup links and doesn't crash.
- `let watcher = OutputDeviceWatcher::start(|| {}).unwrap();`: No device changes during the test; this proves the listener installs and that dropping it returns, so the callback can be freed safely.
- `request_notifications();`: A test binary isn't an app bundle, where the notification center would abort the process.
- `let helper = FakeProcess::start(`: Electron and Chromium start helpers like this directly, so Launch Services doesn't know them as apps.
- `use std::sync::{Arc, Mutex};`: One test, since the receiver is process-wide.
- `let _ = login_item();`: A test binary isn't an app bundle, so macOS can't register it; this proves the call links and runs.
- `assert_eq!(LoginItem::from_code(3), LoginItem::Off);`: notFound: an installed app that has never registered reports this.

### `src-tauri/src/audio/mic.rs`

- `pub id: String,`: Stable across restarts and reconnects; stored in settings.
- `pub fn start(`: Starts capturing from `preferred` (a device id from settings) or the default microphone, asking for permission first if needed (this blocks until the prompt is answered). If the preferred device is missing, capture falls back to the default and says so through `on_error`. Interleaved buffers go to `frames`; when the pipeline falls behind, buffers are dropped rather than blocking the audio thread. Stream failures after start go to `on_error`.
- `use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};`: Overruns, automatic reroutes to a new default device, and a refused real-time priority leave the stream running.

### `src-tauri/src/audio/mod.rs`

- `pub struct Buffer`: Interleaved samples and the rate the device captured them at. The rate can change during a recording, for example when a Bluetooth headset switches profile, so it travels with every buffer.

### `src-tauri/src/audio/resample.rs`

- `pub struct To16k`: Accepts mono samples in pieces of any size and returns 16 kHz samples as they become available. The resampler's startup delay is trimmed, so output sample N lines up with input time N / 16 kHz.
- `pub fn finish(self) -> Vec<f32>`: Returns the output still held back, so that everything this resampler returned lasts as long as everything it received, to the nearest 16 kHz sample. Call it before replacing the resampler, so later audio keeps its timing.
- `while inner.emitted < total`: Silence pushes the held-back input, and the resampler's delay, through.

### `src-tauri/src/audio/system.rs`

- `const SETTLE: Duration = Duration::from_millis(300);`: How long to let a device switch settle before rebuilding, so a burst of notifications (AirPods often send several) rebuilds once.
- `const MAX_GAP: Duration = Duration::from_secs(10);`: The longest gap filled with silence after a rebuild. Longer outages, such as a rebuild that failed and succeeded on a later change, shift later times.
- `trait TapStarter: Send + 'static`: Starts a tap on the current default output device. A trait so tests can stand in for Core Audio.
- `pub fn start(`: Starts capturing system audio, asking for permission first if needed (this blocks until the prompt is answered). When macOS won't report the permission, capture starts anyway; a denied permission then records silence. When the default output device changes, capture moves to the new device.
- `let (changes, changed) = sync_channel(1);`: One pending signal is enough: a rebuild always uses the device current then.
- `let watcher = watch(Box::new(move ||`: Without the watcher, capture still works but stays on this device.
- `drop(self.tap.take());`: Stop the old tap first, so its last buffers can't interleave with the new one's.
- `fn start_tap(&mut self, gap_from: Option<Instant>) -> Result<Format, String>`: Starts a tap that sends to `frames`. After a rebuild, `gap_from` is when the old tap's last buffer arrived: the new tap first sends silence for the time since, up to `MAX_GAP`, so transcript times stay in step.
- `fn check_access(`: Decides whether to start capture from the permission status, asking first when it's undecided. An unknown status lets capture proceed.
- `assert!(check_access(Some(Permission::NotDetermined), || None).is_ok());`: If macOS won't let the app ask, starting the tap shows the prompt instead.
