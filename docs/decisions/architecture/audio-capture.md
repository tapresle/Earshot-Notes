# Audio capture

## Notes

These notes were once comments in the code. The code has no comments now (see [Ban code comments](../process/no-code-comments.md#ban-code-comments)). Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line that the comment sat above, as it read on 2026-12-02. When you change that code, change or remove its note here.

### `src-tauri/crates/macos-audio/native/audio_tap.m`

- Two blocks of code use this value: `rate_listener` writes it, and the IO block reads it. Both run on `queue`, which runs one block at a time. So they never touch the value at the same time.
  Code: `double sample_rate;`
- To stop, the code first waits for any IO block or rate block that is already in the queue. So the callback never runs after the stop.
  Code: `if (t->queue) dispatch_sync(t->queue, ^{});`
- Calls play on the default output device. The default system output device is only where alert sounds play, and it can be a different device. So Earshot Notes listens to the default output device.
  Code: `AudioObjectID output = kAudioObjectUnknown;`
- Earshot Notes uses the rate of the tap only when the device does not tell its own rate.
  Code: `Float64 device_rate = 0;`
- The code waits for a notification that is already in the queue. So the callback never runs after this returns.
  Code: `dispatch_sync(w->queue, ^{});`
- This finds the app that a process belongs to. Browsers and Electron apps capture audio in a helper. The helper is inside the app bundle and starts directly, so Launch Services does not know it as an app. So the name comes from the path of the program. Earshot Notes uses the outermost `.app` in the path. If there is none, it uses the app that Launch Services knows. If there is none, it uses the name of the program.
  Code: `static NSString *app_name(pid_t pid)`
- A process can stop between the time it is listed and the time it is read. The code then skips it.
  Code: `if (AudioObjectGetPropertyData(id, &kRunningInputAddress, 0, NULL, &size, &running) !=`
- Notifications: `UNUserNotificationCenter` crashes the whole process when the process is not an app bundle. Tests and development builds are not app bundles. So every call checks first.
  Code: `static NSString *const kAskCategory = @"earshot.ask";`
- Only the private TCC framework can check and ask for permission to record system audio. Earshot Notes finds it when the app runs, not when the app is built. So if a future macOS changes it, the permission shows as "unknown", and the app still opens.
  Code: `static CFStringRef const kAudioCaptureService = CFSTR("kTCCServiceAudioCapture");`
- AppKit must be used on the main thread.
  Code: `dispatch_block_t apply = ^{ NSApplication.sharedApplication.applicationIconImage = icon...`
- To show the Dock icon takes a short time to finish. If the app hides the icon again before then, macOS draws the whole menu bar again. So a hide that comes less than 1 second after a show waits until that second has passed.
  Code: `static const NSTimeInterval kSettleAfterShow = 1.0;`
- Every show and every hide adds 1 to this number. A hide that waits checks the number. If a newer show or hide came, the old hide does nothing.
  Code: `static NSUInteger dock_generation;`

### `src-tauri/crates/macos-audio/src/tap.rs`

- This is the rate of the capture device when the capture started. Each buffer carries the rate of that moment, which can be different later.
  Code: `pub sample_rate: u32,`
- This is a running capture of system audio. To drop it stops the capture. After the drop returns, the callback has made its last call.
  Code: `pub struct SystemAudioTap`
- The callback belongs to this struct. Earshot Notes frees it only after the native code stops calling it.
  Code: `callback: *mut Callback,`
- Only `drop` uses the handle, and the native code calls the callback one call at a time. So it is safe to send the tap to another thread.
  Code: `unsafe impl Send for SystemAudioTap {}`
- This starts to capture all sound that the Mac plays, except the sound of this app. `on_samples` gets the interleaved samples (the channels take turns, one sample each) and the rate they were captured at. It runs on a real-time audio thread, so it must never wait.
  Code: `pub fn start(`
- This watches the default output device, which is the device that calls play through. To drop it stops the watch. After the drop returns, the callback has made its last call.
  Code: `pub struct OutputDeviceWatcher`

### `src-tauri/crates/macos-audio/src/notifications.rs`

- This shows a notification. It waits up to 2 seconds for macOS to accept it. Accepted does not mean shown: macOS settings or Focus can still hide it.
  Code: `pub fn notify(title: &str, body: &str) -> Result<(), NotifyError>`
- This gives one line about the notification settings of the app, such as its permission and alert style. It gives `None` when macOS cannot tell, for example outside an app bundle. It waits up to 2 seconds, so do not call it on the main thread.
  Code: `pub fn notification_settings() -> Option<String>`
- This tells if the app can show notifications. It waits up to 2 seconds for macOS, so do not call it on the main thread.
  Code: `pub fn notification_permission() -> NotificationPermission`
- This gets the answers to the questions that `ask` shows. Only one receiver works at a time: a new one replaces the last one. When you drop it, answers stop going to its callback.
  Code: `pub struct NotificationAnswers`
- The code copies the callback, so the callback runs after the lock is released.
  Code: `let callback = answers()`

### `src-tauri/crates/macos-audio/src/app.rs`

- This hides the Dock icon after the app lets the next app come to the front, as menu bar apps do. So macOS does not draw the whole menu bar again. Call it on the main thread.
  Code: `pub fn hide_dock_icon()`
- This sets the Dock icon from image data such as a PNG. Only development builds need it. A bundled app gets its icon from its bundle.
  Code: `pub fn set_app_icon(image: &[u8]) -> Result<(), String>`
- This reads `SMAppServiceStatus`. Earshot Notes treats `notFound` (3) as off. macOS reports `notFound` for an installed app that never registered, and only a registration changes it. Where a registration cannot work, for example in a development build, `set_login_item` returns the reason that macOS gives.
  Code: `fn from_code(code: i32) -> Self`
- This tells if macOS opened the app as a login item. The answer is correct only while the app finishes its launch, for example during the setup of Tauri.
  Code: `pub fn launched_as_login_item() -> bool`

### `src-tauri/crates/macos-audio/src/permissions.rs`

- This asks for access to the microphone if necessary, and waits for the answer. It waits, so never call it on the UI thread.
  Code: `pub fn request_mic_access() -> bool`
- This gives the permission to record system audio. It gives `None` when macOS does not let the app check, because the private API is not there.
  Code: `pub fn system_audio_permission() -> Option<Permission>`
- This asks for access to record system audio if necessary, and waits for the answer. It gives `None` when macOS does not let the app ask directly. It waits, so never call it on the UI thread.
  Code: `pub fn request_system_audio_access() -> Option<bool>`

### `src-tauri/crates/macos-audio/src/tap/tests.rs`

- In a test: no device changes during the test. The test proves that the listener starts, and that a drop returns, so the callback is safe to free.
  Code: `let watcher = OutputDeviceWatcher::start(|| {}).unwrap();`

### `src-tauri/crates/macos-audio/src/microphone/tests.rs`

- In a test: Electron and Chromium start helpers directly, like this one. So Launch Services does not know them as apps.
  Code: `let helper = FakeProcess::start(`

### `src-tauri/crates/macos-audio/src/notifications/tests.rs`

- In a test: a test program is not an app bundle, where the notification center would stop the process.
  Code: `request_notifications();`
- In a test: there is only one test, because the whole process has only one receiver.
  Code: `use std::sync::{Arc, Mutex};`

### `src-tauri/crates/macos-audio/src/app/tests.rs`

- In a test: a test program is not an app bundle, so macOS cannot register it. The test proves that the call links and runs.
  Code: `let _ = login_item();`
- In a test: an installed app that never registered reports `notFound`.
  Code: `assert_eq!(LoginItem::from_code(3), LoginItem::Off);`

### `src-tauri/crates/macos-audio/src/permissions/tests.rs`

- In a test: any status is correct. The test proves that the native library links and runs.
  Code: `let _ = mic_permission();`
- In a test: on current macOS the private TCC API is there, so a status comes back. Any status is correct. The test proves that the lookup links and does not crash.
  Code: `assert!(`

### `src-tauri/src/audio/mic.rs`

- The ID of a device stays the same after a restart or a reconnect. Earshot Notes stores it in settings.
  Code: `pub id: String,`
- This starts to capture from the microphone that you chose in settings (`preferred`), or from the default microphone. It asks for permission first if necessary, and waits for your answer. If the chosen microphone is not there, it uses the default and says so through `on_error`. Buffers of interleaved samples go to `frames`. When the next step is too slow, Earshot Notes drops buffers, so the audio thread never waits. Failures of the stream after the start go to `on_error`.
  Code: `pub fn start(`
- Some errors do not stop the stream: overruns, a change to a new default device that macOS does itself, and a refusal of real-time priority. Earshot Notes keeps recording after them.
  Code: `use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};`

### `src-tauri/src/audio/mod.rs`

- A buffer holds interleaved samples and the rate that the device captured them at. The rate can change during a recording, for example when a Bluetooth headset changes its profile. So the rate goes with every buffer.
  Code: `pub struct Buffer`

### `src-tauri/src/audio/resample.rs`

- This changes audio of one channel to 16 kHz. It accepts pieces of any size and returns 16 kHz samples when they are ready. It removes the delay at the start, so output sample N is at the same time as input time N / 16 kHz.
  Code: `pub struct To16k`
- This returns the output that is still held back. Then all the output lasts as long as all the input, to the nearest 16 kHz sample. Call it before you replace the resampler, so later audio keeps its timing.
  Code: `pub fn finish(self) -> Vec<f32>`
- The code adds silence to push the held-back input, and the delay of the resampler, out.
  Code: `while inner.emitted < total`

### `src-tauri/src/audio/system.rs`

- After a device change, Earshot Notes waits 300 ms before it starts again on the new device. AirPods often send many notifications in a row, and this way Earshot Notes starts again only one time.
  Code: `const SETTLE: Duration = Duration::from_millis(300);`
- After a restart on a new device, Earshot Notes fills the gap with silence, up to 10 seconds. A longer gap moves later times in the transcript. For example, a restart can fail, and then work at a later device change.
  Code: `const MAX_GAP: Duration = Duration::from_secs(10);`
- This starts a tap on the current default output device. It is a trait, so tests can use a fake in place of Core Audio.
  Code: `trait TapStarter: Send + 'static`
- This starts to capture system audio. It asks for permission first if necessary, and waits for your answer. When macOS does not report the permission, the capture starts anyway. If you refused the permission, the recording is silent. When the default output device changes, the capture moves to the new device.
  Code: `pub fn start(`
- One signal that waits is enough. A restart always uses the device that is the default at that time.
  Code: `let (changes, changed) = sync_channel(1);`
- Without the watcher, the capture still works, but it stays on this device.
  Code: `let watcher = watch(Box::new(move ||`
- Earshot Notes stops the old tap first. So the last buffers of the old tap cannot mix with the buffers of the new tap.
  Code: `drop(self.tap.take());`
- This starts a tap that sends to `frames`. After a restart, `gap_from` is the time when the last buffer of the old tap came. The new tap first sends silence for the time since then, up to `MAX_GAP`. So the times in the transcript stay correct.
  Code: `fn start_tap(&mut self, gap_from: Option<Instant>) -> Result<Format, String>`
- This decides from the permission status if the capture can start. If you did not answer yet, it asks first. If the status is unknown, the capture starts.
  Code: `fn check_access(`

### `src-tauri/src/audio/system/tests.rs`

- In a test: if macOS does not let the app ask, the start of the tap shows the question instead.
  Code: `assert!(check_access(Some(Permission::NotDetermined), || None).is_ok());`

## Decisions

### Capture microphone and system audio as separate streams

#### Context

Meeting note apps that you pay for transcribe both sides of a call. They do this without a bot that joins the meeting. Two limits of Whistle make this harder:

- Whistle cannot tell speakers apart (it has no speaker diarization).
- Whistle takes at most 30 seconds of 16 kHz mono audio at a time.

#### Decision

Record two separate streams of audio:

- The microphone. Its lines get the label "Me".
- The system audio, which is what your Mac plays. Its lines get the label "Them".

The app changes each stream to 16 kHz mono. Then it cuts each stream at pauses, into parts of 28 seconds or less.

How each system records the system audio:

- **macOS:** Core Audio process taps. macOS has this API from version 14.2. The app needs macOS 26, because of the needle engine. The app reaches the taps through a small Objective-C static library with a C ABI, in `src-tauri/crates/macos-audio`. The first plan used Swift. Objective-C replaced it for two reasons:
  - Every API that the library uses is in C or Objective-C.
  - To link a Swift static library into Rust, you must connect the Swift runtime by hand.
- **Windows (later):** WASAPI loopback, through `cpal`.
- **Linux (later):** a monitor source of PulseAudio or PipeWire.

#### Alternatives considered

- **The microphone only:** This is simpler. But when you wear headphones, it does not hear the other side. Also, it cannot tell speakers apart.
- **A model that tells speakers apart (diarization):** This adds a second model, and the time that it takes. Also, it still gives only labels such as "Speaker 2", not names.

#### Consequences

- You get labels for the speakers with no model. But everyone on the other side of the call shares one label, "Them".
- The app needs macOS 26 in all cases (see the needle ADR). macOS 26 has process taps.
- The app needs two permissions: the microphone, and audio capture.
  - Before a recording starts, the app checks if you denied the microphone.
  - macOS has no public API for the permission to record system audio. So the app checks it and asks for it through the private TCC framework (`TCCAccessPreflight` and `TCCAccessRequest` for `kTCCServiceAudioCapture`). `crates/macos-audio` loads these functions while the app runs. So before a recording starts, the app also checks if you denied this permission. Then it records with the microphone only, and shows a warning.
  - A later macOS can remove those functions. Then the app starts the tap anyway, and macOS asks you for the permission. The transcript panel tells you where to allow it.
- Each stream starts on its own. If one stream fails, the recording continues with the other. The window names the source that is missing.

## Changes

- 2026-10-03: Added "Capture microphone and system audio as separate streams".
- 2026-12-16: Merged from `20261202-audio-capture-notes.md`, `20261003-mic-and-system-audio.md`.
