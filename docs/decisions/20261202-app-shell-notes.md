# App shell and commands: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/commands/mod.rs`

- `File overview`: Tauri command handlers. Keep them thin: validate, call into a module, map errors. Synchronous commands run on the main thread, so a command that touches the database, the disk, or another thread is `async` and does that work through [`blocking`].
- `pub(crate) fn open_with_system(target: &str, what: &str) -> CommandResult<()>`: Opens a URL with the system's default handler, such as the browser or System Settings. Callers build `target` themselves; never pass one from the UI.
- `pub(crate) async fn blocking<T: Send + 'static>(`: Runs blocking work, such as a SQLite query, on the async runtime's blocking thread pool, so it never holds up the main thread or an async worker.

### `src-tauri/src/commands/models.rs`

- `pub fn open_model_page(model_id: String) -> CommandResult<()>`: Opens a known model's Hugging Face page in the browser. The UI names the model; the URL comes from the pinned registry.
- `pub fn download_model(`: Downloads a known model by id. Only models in the pinned registry can be fetched; the UI never supplies a URL.
- `pub async fn import_model(`: Copies a GGUF file the user picked into the models folder. It becomes the summary model only when no other model is installed. Hashing a multi-gigabyte file takes a few seconds, so this runs off the main thread.

### `src-tauri/src/commands/recording.rs`

- `struct RecordingChanged`: Starts recording the microphone ("me") and system audio ("them"). Runs off the main thread because the microphone permission prompt blocks until answered. Sent as `recording:changed` whenever a recording starts or stops, from the window or the menu bar, so every view shows the same state.
- `pub(crate) fn start(app: &AppHandle, meeting_id: i64) -> CommandResult<StartReport>`: Starts recording the microphone ("me") and system audio ("them") for a meeting, then tells the UI and the menu bar. Blocks until any permission prompt is answered, so never call it on the main thread.
- `pub(crate) fn stop(app: &AppHandle) -> CommandResult<Option<i64>>`: Stops the active recording and tells the UI and the menu bar. Waits for the audio pipelines to finish, so never call it on the main thread.
- `pub(crate) fn stop_meeting(app: &AppHandle, meeting_id: i64) -> CommandResult<Option<i64>>`: Stops the recording only if it belongs to `meeting_id`, so a call that ends never stops a recording you started since it let go of the microphone. See [`stop`].
- `pub(crate) fn record_new_meeting(app: &AppHandle, title: &str) -> Result<i64, String>`: Creates a meeting with this title and records it. A meeting that couldn't start recording is deleted again, so a failed attempt leaves nothing behind. Blocks like [`start`].
- `fn watch_calls_for_recording(app: &AppHandle)`: Starts or stops the call watch on the blocking pool, never on the caller's thread. The call watch's own thread starts and stops recordings through here, and stopping the watch joins that thread, so a direct call would wait on itself.
- `fn summarize_when_transcribed(app: &AppHandle, store: &Store, meeting_id: i64)`: With **Summarize a meeting when I stop recording** on, summarizes the meeting once the segments the stop flushed are transcribed and saved, so the summary covers the whole transcript (#142). Quitting stops the recording without coming through here.

### `src-tauri/src/commands/settings.rs`

- `pub struct LaunchAtLogin`: Whether Earshot Notes opens at login. macOS keeps this, not the settings table, so it stays right when you change it in System Settings.
- `pub async fn set_record_calls(app: AppHandle, enabled: bool) -> CommandResult<()>`: Turns recording calls on or off, starting or stopping the watch for them. See [`save_and_watch_calls`].
- `fn save_and_watch_calls(`: Saves the setting first, so `call_detection::sync` reads the new value, then starts or stops the watch. When the watch can't start, the setting is saved as off again, so a failure leaves it off.
- `pub async fn notification_permission() -> CommandResult<NotificationPermission>`: Whether Earshot Notes may show notifications. Waits on macOS, so it runs off the main thread.
- `pub async fn remove_model(`: Deletes an installed summary model to free disk space. Refused while a summary is running. If it was the selected model, summaries switch to the newest remaining one.

### `src-tauri/src/commands/setup.rs`

- `pub async fn request_mic_permission() -> CommandResult<Permission>`: Shows the macOS microphone prompt if it hasn't been answered, and returns the result. Blocks until answered, so it runs off the main thread.
- `pub async fn request_system_audio_permission() -> CommandResult<Option<Permission>>`: Shows the macOS system audio recording prompt if it hasn't been answered, and returns the result. When macOS doesn't let the app ask directly, this briefly starts the system audio tap instead, which makes macOS show the prompt, and returns null because the answer can't be read.
- `pub enum PrivacyPane`: The Privacy & Security panes the app links to. A fixed list, so the UI can't open arbitrary URLs.

### `src-tauri/src/commands/transcription.rs`

- `pub async fn select_transcription_model(`: Chooses the model for recordings started from now on, and loads it now: choosing Whisper loads it, and choosing Whistle frees Whisper's memory.

### `src-tauri/src/commands/updates.rs`

- `pub async fn check_for_update() -> CommandResult<UpdateCheck>`: Asks GitHub for the latest release. Makes a network request, so the UI calls it only when you press the button.
- `pub fn open_release_page(version: String) -> CommandResult<()>`: Opens a release's page in the browser. The UI passes only the version.

### `src-tauri/src/export.rs`

- `pub fn write_meetings(meetings: &[ExportMeeting], dir: &Path, tz: &TimeZone) -> ExportR...`: Writes one file per meeting into `dir`. Existing files are never overwritten: a name that's taken gets a numeric suffix. A failure on one meeting is reported and the rest are still written.
- `fn demote_headings(markdown: &str) -> String`: Moves headings down one level so they nest under the file's `##` sections. Lines inside fenced code blocks are left alone.

### `src-tauri/src/lib.rs`

- `const EXIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);`: How long quitting waits for the transcription worker and the model worker each to free their models.
- `fn logger() -> tauri::plugin::TauriPlugin<tauri::Wry>`: Logs to stderr and to a file in the system log folder (`~/Library/Logs/<bundle id>/Earshot Notes.log` on macOS, named after the product). Nothing is sent anywhere else.
- `.level(log::LevelFilter::Warn)`: Dependencies only report problems; the app itself also reports what it did.
- `let bundled_whistle = app.path().resource_dir()?.join(WHISTLE_FILE);`: A model in the user's data folder (from a future update) wins over the bundled one.
- `if macos_audio::launched_as_login_item()`: The window starts hidden (see tauri.conf.json), so a launch at login can stay in the menu bar without the window flashing open.
- `app.state::<CallWatch>().stop();`: First, so no call starts a recording while the app exits.
- `fn watch_calls_if_on(app: &tauri::AppHandle)`: Starts the transcription worker. Saved segments are pushed to the UI as `transcript:segment` events, and previews of open segments as `transcript:preview` events, which are never saved. On failure, recording is disabled but the rest of the app keeps working. Starts watching for calls if **Record calls automatically** is on. No recording runs at launch, so **Stop recording when a call ends** starts nothing here. A failure is logged; the setting stays on, so the next launch tries again.

### `src-tauri/src/tray.rs`

- `tauri::async_runtime::spawn_blocking(move || toggle_recording(&app));`: Starting can wait on a permission prompt, and stopping on the audio pipelines, so neither runs on the main thread.
- `fn open_stopped_meeting(app: &AppHandle, stopped: Option<i64>)`: A stop from the menu bar shows the window and opens the meeting that stopped, so its transcript and summary are right there (#184). A failed stop leaves the window alone; the failure surfaces as before.

### `src-tauri/src/updates.rs`

- `const MAX_RESPONSE_BYTES: u64 = 1 << 20;`: Release notes are a few kilobytes; anything far larger isn't a release.
- `fn from_str(text: &str) -> Result<Self, Self::Err>`: Accepts `1.2.3` or `v1.2.3`, and nothing else, so a version can safely become part of a URL.
- `403 | 429 => return Err(UpdateError::RateLimited),`: GitHub answers 403 when the hourly limit for unauthenticated requests runs out.
- `pub fn release_page(version: &str) -> Result<String, UpdateError>`: The release page for a version. The URL is built here, never taken from GitHub's answer.
- `pub fn display_notes(body: &str) -> String`: Prepares release notes for the app's Markdown renderer, which has no links: each link becomes its text, and the download section, which lists a file and its checksum, is left out because the release page has it. Headings move down a level to sit under the Updates heading in Settings.
- `.header(`: GitHub refuses requests without a user agent.

### `src-tauri/src/window.rs`

- `File overview`: The main window and the Dock icon. Closing the window hides it, and Earshot Notes keeps running in the menu bar without a Dock icon until the window opens again.
- `fn restore_dev_icon()`: A development build isn't bundled, so Tauri sets its Dock icon once at startup, and macOS shows a generic "exec" icon whenever the Dock icon comes back. Setting it again fixes that. A bundled app's icon comes from its bundle.
- `pub fn hide<R: Runtime>(window: &Window<R>)`: Hides a window instead of closing it, and hides the Dock icon. The page stays loaded, so it keeps receiving events and opens again where it was.
- `pub fn hide_dock_icon<R: Runtime>(app: &AppHandle<R>)`: Hides the Dock icon and app switcher entry, leaving the menu bar icon. The app steps aside first, so macOS switches to the next app as usual instead of redrawing the whole menu bar.
- `fn on_main_thread<R: Runtime>(app: &AppHandle<R>, work: fn())`: AppKit calls must run on the main thread; this keeps their order too.
