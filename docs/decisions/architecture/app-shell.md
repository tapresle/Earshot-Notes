# App shell and commands

## Notes

### `src-tauri/src/commands/mod.rs`

- The window asks the Rust core to do work through Tauri commands. Each command stays short: it checks its input, calls a module to do the work, and turns errors into messages. A command that is not `async` runs on the main thread, and the window freezes while it runs. So a command that uses the database, the disk, or another thread is `async`. It does that work through `blocking`.
  Code: the whole file
- This opens a link with the app that macOS uses for it, such as the browser or System Settings. The Rust code makes the link itself. Never pass a link that comes from the window.
  Code: `pub(crate) fn open_with_system(target: &str, what: &str) -> CommandResult<()>`
- Some work makes the thread wait, such as a SQLite query. This runs that work on a separate group of threads. So it never stops the main thread or an async task.
  Code: `pub(crate) async fn blocking<T: Send + 'static>(`

### `src-tauri/src/commands/models.rs`

- This opens the Hugging Face page of a known model in the browser. The window sends only the name of the model. The link comes from the fixed list of models in the code.
  Code: `pub fn open_model_page(model_id: String) -> CommandResult<()>`
- This downloads a known model by its ID. Earshot Notes can download only the models in its fixed list. The window never sends a link.
  Code: `pub fn download_model(`
- This copies a GGUF file that you picked into the models folder. It becomes the summary model only when no other model is installed. To check a file of many gigabytes takes a few seconds, so this runs off the main thread.
  Code: `pub async fn import_model(`

### `src-tauri/src/commands/recording.rs`

- Earshot Notes sends `recording:changed` each time a recording starts or stops, from the window or from the menu bar. So every view shows the same state.
  Code: `struct RecordingChanged`
- This starts a recording of your microphone (**Me**) and the sound of your Mac (**Them**) for a meeting. Then it tells the window and the menu bar. It waits until you answer any permission question from macOS. So never call it on the main thread.
  Code: `pub(crate) fn start(app: &AppHandle, meeting_id: i64) -> CommandResult<StartReport>`
- This stops the recording that runs now, and tells the window and the menu bar. It waits for the audio to finish its trip through the app. So never call it on the main thread.
  Code: `pub(crate) fn stop(app: &AppHandle) -> CommandResult<Option<i64>>`
- When a call ends, Earshot Notes stops the recording of that call, and nothing else. First it checks one thing: is the recording that runs now the one for this meeting? If yes, it stops it, the same as when you press **Stop recording** (`stop`). If you already stopped it, or started a new recording, it does nothing.
  Code: `pub(crate) fn stop_meeting(app: &AppHandle, meeting_id: i64) -> CommandResult<Option<i64>>`
- This makes a meeting with this title and records it. If the recording cannot start, Earshot Notes deletes the meeting again. So a failed try leaves nothing behind. It waits for permission questions, the same as `start`.
  Code: `pub(crate) fn record_new_meeting(app: &AppHandle, title: &str) -> Result<i64, String>`
- The call watch has its own thread. That thread starts and stops recordings through this code. To stop the watch, Earshot Notes waits for that thread to finish. If the thread did this itself, it would wait for itself and never finish. So this code starts or stops the watch on a separate group of threads, never on the thread that called it.
  Code: `fn watch_calls_for_recording(app: &AppHandle)`
- After you stop, Earshot Notes waits until the last pieces of speech are turned into text and saved. Then it groups the meeting by voice if **Group speakers by voice** is on, and makes the summary if **Summarize a meeting when I stop recording** is on. So both cover the whole transcript (#142). When you quit, the recording stops without this code.
  Code: `fn after_transcription(app: &AppHandle, store: &Store, meeting_id: i64)`

### `src-tauri/src/commands/settings.rs`

- This tells if Earshot Notes opens when you log in. macOS keeps this setting, not the settings table. So it stays correct when you change it in System Settings.
  Code: `pub struct LaunchAtLogin`

### `src-tauri/src/commands/call_settings.rs`

- This turns the recording of calls on or off, and starts or stops the watch for calls. See `save_and_watch_calls`.
  Code: `pub async fn set_record_calls(app: AppHandle, enabled: bool) -> CommandResult<()>`
- Earshot Notes saves the setting first, so `call_detection::sync` reads the new value. Then it starts or stops the watch. If the watch cannot start, Earshot Notes saves the setting as off again. So a failure leaves the setting off.
  Code: `fn save_and_watch_calls(`
- This tells if Earshot Notes can show notifications. It waits for macOS, so it runs off the main thread.
  Code: `pub async fn notification_permission() -> CommandResult<NotificationPermission>`

### `src-tauri/src/commands/model_settings.rs`

- This deletes an installed summary model to make disk space free. Earshot Notes refuses while a summary runs. If you delete the selected model, summaries use the newest model that is left.
  Code: `pub async fn remove_model(`

### `src-tauri/src/commands/setup.rs`

- This shows the macOS question about the microphone if you did not answer it yet, and returns your answer. It waits for your answer, so it runs off the main thread.
  Code: `pub async fn request_mic_permission() -> CommandResult<Permission>`
- This shows the macOS question about system audio recording if you did not answer it yet, and returns your answer. Sometimes macOS does not let the app ask. Then Earshot Notes starts to capture system audio for a short time, which makes macOS show the question. In that case it returns null, because it cannot read your answer.
  Code: `pub async fn request_system_audio_permission() -> CommandResult<Option<Permission>>`
- These are the Privacy & Security pages that the app links to. The list is fixed, so the window cannot open any other link.
  Code: `pub enum PrivacyPane`

### `src-tauri/src/commands/transcription.rs`

- This chooses the model for recordings that you start from now on, and loads it now. When you choose Whisper, Earshot Notes loads it. When you choose Whistle, Earshot Notes frees the memory that Whisper used.
  Code: `pub async fn select_transcription_model(`

### `src-tauri/src/commands/updates.rs`

- This asks GitHub for the latest release. It uses the network, so the window calls it only when you press the button.
  Code: `pub async fn check_for_update() -> CommandResult<UpdateCheck>`
- This opens the page of a release in the browser. The window sends only the version.
  Code: `pub fn open_release_page(version: String) -> CommandResult<()>`

### `src-tauri/src/export.rs`

- Export writes one file for each meeting into the folder. It never writes over a file that is there. If the name is in use, it adds a number to the name. If one meeting fails, Earshot Notes reports it and still writes the others.
  Code: `pub fn write_meetings(meetings: &[ExportMeeting], dir: &Path, tz: &TimeZone) -> ExportR...`
- This moves each heading down one level, so it fits under the `##` sections of the file. It does not change lines inside code blocks.
  Code: `fn demote_headings(markdown: &str) -> String`
- A line that a mark covers is bold, as in the window (#395).
  Code: `let text = if is_marked(&meeting.marks, segment) {`

### `src-tauri/src/lib.rs`

- When you quit, Earshot Notes waits up to 3 seconds for the transcription worker to free its model. Then it waits up to 3 seconds for the model worker to do the same.
  Code: `const EXIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);`
- Earshot Notes writes its log to stderr and to a file in the system log folder. On macOS that file is `~/Library/Logs/<bundle id>/Earshot Notes.log`, named after the product. Earshot Notes sends the log nowhere else.
  Code: `fn logger() -> tauri::plugin::TauriPlugin<tauri::Wry>`
- Libraries that Earshot Notes uses write only problems to the log. Earshot Notes itself also writes what it did.
  Code: `.level(log::LevelFilter::Warn)`
- Earshot Notes loads Whistle only from the app bundle. The signature of the app covers that file. Nothing checks a file in your data folder. So Earshot Notes never loads Whistle from your data folder (#366). A new Whistle model comes in a new version of the app.
  Code: `transcribe::whistle::bundled_model(&resources),` in `src-tauri/src/startup/meetings.rs`
- The window starts hidden (see `tauri.conf.json`). So when the app opens at login, it can stay in the menu bar, and the window does not show for a moment.
  Code: `if opened_at_login`
- macOS answers this question correctly only while the app finishes its launch. The database opens later, on its own thread. So setup asks one time and keeps the answer.
  Code: `let opened_at_login = macos_audio::launched_as_login_item();`
- When you quit, Earshot Notes stops the call watch first. So no call can start a recording while the app closes.
  Code: `app.state::<CallWatch>().stop();`
- At launch, Earshot Notes starts the watch for calls if **Record calls automatically** is on. No recording runs at launch, so **Stop recording when a call ends** starts nothing here. If the watch fails, Earshot Notes writes it to the log. The setting stays on, so the app tries again at the next launch.
  Code: `if let Err(error) = call_detection::sync(app)` in `src-tauri/src/startup/meetings.rs`

### `src-tauri/src/startup/transcription.rs`

- This starts the transcription worker. Each saved piece of text goes to the window as a `transcript:segment` event. Each preview of the words that someone still speaks goes as a `transcript:preview` event, and Earshot Notes never saves previews. If the worker cannot start, you cannot record, but the rest of the app works.
  Code: `pub(crate) fn spawn_transcription(`

### `src-tauri/src/tray.rs`

- To start a recording can mean a wait for a permission question. To stop a recording can mean a wait for the audio to finish. So neither one runs on the main thread.
  Code: `tauri::async_runtime::spawn_blocking(move || toggle_recording(&app));`
- When you stop a recording from the menu bar, Earshot Notes shows the window and opens that meeting. So its transcript and summary are in front of you (#184). If the stop fails, the window does not change, and the failure shows as before.
  Code: `fn open_stopped_meeting(app: &AppHandle, stopped: Option<i64>)`

### `src-tauri/src/updates.rs`

- Release notes are a few kilobytes. An answer larger than 1 MB is not a release. So Earshot Notes stops at 1 MB and reports an error.
  Code: `const MAX_RESPONSE_BYTES: u64 = 1 << 20;`
- Earshot Notes accepts a version only as `1.2.3` or `v1.2.3`. So a version is safe to put in a link.
  Code: `fn from_str(text: &str) -> Result<Self, Self::Err>`
- GitHub answers 403 when the hourly limit for requests without a sign-in is used up.
  Code: `403 | 429 => return Err(UpdateError::RateLimited),`
- This makes the link to the page of a release. Earshot Notes makes the link here, and never takes it from the answer that GitHub sends.
  Code: `pub fn release_page(version: &str) -> Result<String, UpdateError>`
- This prepares release notes for the app's Markdown view, which shows no links. Each link becomes its text. Earshot Notes leaves out the download section, which lists a file and its checksum, because the release page has it. Headings move down one level, to fit under the **Updates** heading in Settings.
  Code: `pub fn display_notes(body: &str) -> String`
- GitHub refuses a request that has no user agent.
  Code: `.header(`

### `src-tauri/src/window.rs`

- This file controls the main window and the Dock icon. When you close the window, Earshot Notes hides it. The app keeps running in the menu bar, with no Dock icon, until the window opens again.
  Code: the whole file
- A development build is not a full app bundle. So Tauri sets its Dock icon one time at start. After that, macOS shows a plain "exec" icon each time the Dock icon comes back. Earshot Notes sets the icon again to fix this. A bundled app gets its icon from its bundle.
  Code: `fn restore_dev_icon()`
- This hides a window instead of closing it, and hides the Dock icon. The page stays loaded. So it still gets events, and it opens again where you left it.
  Code: `pub fn hide<R: Runtime>(window: &Window<R>)`
- This hides the Dock icon and the entry in the app switcher, and keeps the menu bar icon. The app first lets the next app come to the front. So macOS changes apps as usual, and does not draw the whole menu bar again.
  Code: `pub fn hide_dock_icon<R: Runtime>(app: &AppHandle<R>)`
- AppKit calls must run on the main thread. There, they also stay in order.
  Code: `fn on_main_thread<R: Runtime>(app: &AppHandle<R>, work: fn())`

## Decisions

### App shell

#### Context

The app ships on macOS first. It also needs a path to Windows and Linux. Most of the hard work happens outside the window, in native code:

- It records audio.
- It transcribes the audio with Whistle, through a C API.
- It runs the AI model with llama.cpp.

The window is an editor for documents, with lists and panels.

#### Decision

Use Tauri 2. Tauri splits the app in two parts:

- A core, written in Rust, does the audio, the AI models, and the storage.
- A window, written in React and TypeScript, shows the app. It runs in the web view that the system already has.

#### Alternatives considered

- **Native SwiftUI:** This looks and feels the most like a Mac app. It also makes it the easiest to record system audio. But for Windows and Linux, you must write the whole window again.
- **Electron:** It has good tools for all three systems. But the app is much larger (about 150 MB). Also, the AI models must run through Node add-ons.

#### Consequences

- Rust calls the C APIs of Whistle and llama.cpp directly. No other runtime sits between them.
- All three systems share most of the code. Only two parts are different for each system: the recording of system audio, and the build of the native libraries.
- Each system shows the window with a different web view (WebKit, WebView2, and WebKitGTK). So the window can look a little different on each one. The UI tests run in jsdom, not in these web views. So you must check these differences yourself.

## Changes

- 2026-10-03: Added "App shell".
- 2026-12-16: Merged from `20261202-app-shell-notes.md`, `20261003-tauri-react-shell.md`.
