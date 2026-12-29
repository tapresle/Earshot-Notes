# App shell and lifecycle

[Architecture overview](README.md)

Earshot Notes lives in the menu bar. You can close the window, and a recording continues. When you quit, the app must free the native models in a fixed order. This page covers what happens at start, the menu bar and the window, quitting, export, the limits on network use, and how the app is packaged.

## Startup

When the app starts, it makes the menu bar icon and opens the database on its own thread. After that, it loads the speech model and starts everything else. When the database cannot open, the window shows the recovery screen or an error (see [Storage](storage.md#encryption)). If the speech model fails to load, the rest of the app still works. If macOS opened the app at login, the window stays hidden.

```mermaid
sequenceDiagram
    autonumber
    participant Tauri as tauri::Builder (lib.rs run)
    participant Store
    participant TW as TranscriptionWorker
    participant MW as ModelWorker
    participant Tray as tray
    participant Win as window

    Tauri->>Tauri: logger (stderr + log file), dialog plugin
    Tauri->>Tray: create the menu bar icon and menu,<br/>with recording not available yet
    Tauri->>Store: read the key, encrypt an old database,<br/>open earshot.db, apply migrations
    Note over Tauri,Store: This runs on its own thread. The window shows<br/>"Encrypting your meetings" when it encrypts.
    Tauri->>Store: close_interrupted_recordings
    Tauri->>Store: delete voiceprints older than a day,<br/>then again every hour on its own thread
    Tauri->>TW: spawn: load Whistle from the app bundle
    Note over TW: If Whistle won't load, recording<br/>is unavailable, but the rest still works.
    Tauri->>Store: read transcription_model
    Tauri->>TW: preload(engine): load Whisper if chosen
    Tauri->>MW: spawn (no model loaded yet)
    Tauri->>Tauri: manage Store, Recorder, Recordings,<br/>Transcription, ModelWorker, Downloads, CallWatch
    Tauri->>Tauri: create the recording overlay panel, hidden
    opt record_calls is on
        Tauri->>Tauri: start watching for calls (call_detection::sync)
    end
    Tauri->>Tray: allow recording
    alt opened at login, and the recovery key is saved
        Tauri->>Win: hide the Dock icon, stay in the menu bar
    else opened by you
        Tauri->>Win: show the window (it starts hidden)
    end
    Win->>Win: the page asks setup_complete<br/>and shows the setup checklist if not
```

## Menu bar and window

When you close the window, the app hides it and keeps running in the menu bar.

```mermaid
stateDiagram-v2
    state "Window shown, Dock icon shown" as Shown
    state "Window hidden, menu bar only" as Hidden
    [*] --> Shown: opened by you
    [*] --> Hidden: opened at login
    Shown --> Hidden: close the window<br/>(closing is prevented and the window hides)
    Hidden --> Shown: menu bar "Open", or the Dock icon
    Shown --> [*]: Quit
    Hidden --> [*]: Quit
```

- **The page stays loaded while it is hidden.** So it still gets events, and it opens again where you left it.
- **The Dock icon** shows and hides only through `macos_audio::show_dock_icon` and `hide_dock_icon`, on the main thread. The activation policy of Tauri makes macOS draw the whole menu bar again, so the app does not use it.
- **To record from the menu bar:** the switch runs on the group of threads for slow work. A start makes a meeting with no title and records it. If the recording cannot start, the app deletes that meeting again. Start and stop use the same `commands::recording::start` and `stop` as the window. These send `recording:changed`, and update the status and the icon of the menu. The window then opens the new meeting.
- **To record a new meeting from the window:** turn on **Start recording when I create a new meeting** (`record_new_meetings` in `settings`). Then **New meeting** opens the meeting, and its `RecordingControls` starts the recording one time, as if you clicked **Start recording**. So progress and errors look the same. The window works differently from the menu bar in two ways. It keeps the meeting when the recording cannot start. It starts nothing while a different meeting records.
- **To summarize when a recording stops:** a stop from the window or from the menu bar goes through `commands::recording::stop`. That can summarize the meeting after the stop, also when the window is closed (see [the local AI model](local-ai-model.md)). A quit does not summarize.

## Recording overlay

While a meeting records, a small panel at the edge of the screen draws one waveform (#331). Each bar shows the louder of **Me** and **Them**. While the mouse is over the panel, it shows the **Mark important moment** and **Mute your microphone** buttons above the waveform and a **Stop recording** button below it (#332, #333, #395). While mute is on, the mute button stays, with a red microphone. The panel is an `NSPanel` from `tauri-nspanel`, so it shows over full-screen apps and never takes focus.

```mermaid
sequenceDiagram
    autonumber
    participant Cmd as commands::recording
    participant Ov as overlay
    participant Pipe as recording pipelines
    participant Panel as overlay window

    Cmd->>Ov: announce: show_status(recording)
    Ov->>Ov: wanted = recording and show_recording_overlay
    Ov->>Panel: show at the saved position, or the right edge
    loop 5 times a second, for each source
        Pipe->>Ov: level_sink(source, rms)
        Ov->>Panel: recording:level, only while the panel shows
    end
    Panel->>Panel: click: show_main_window<br/>drag: move the panel
    Ov->>Panel: mouse enters: room above and below,<br/>overlay:hover hovered
    Panel->>Cmd: mute button: set_recording_muted
    Cmd->>Pipe: Me hears silence of the same length
    Cmd->>Panel: recording:muted, and the room above stays while muted
    Panel->>Cmd: mark button: mark_moment
    Cmd->>Panel: saved or failed: the bookmark shows it for 2 seconds
    Panel->>Cmd: stop button: stop_recording_from_overlay,<br/>the same stop as the menu bar
    Ov->>Panel: mouse leaves: back to the waveform,<br/>overlay:hover not hovered
    Panel->>Ov: moved: after you release the mouse button,<br/>overlay::saver snaps it to the nearer side,<br/>left or right, of its screen and saves the position
    Cmd->>Ov: announce: show_status(not recording)
    Ov->>Panel: hide (never close)
```

- **Setup creates the panel hidden.** `announce` in `commands/recording.rs` shows and hides it with the menu bar icon. A failed panel build is logged, and the app continues without the overlay.
- **The buttons show on hover.** WebKit follows the mouse only in the key window, and the panel never is. So a native tracking area (`macos_audio::track_hover`) tells `overlay/window.rs` when the mouse enters and leaves. The panel stays 34 by 154 points. Hidden rows pass clicks through. Moving over the waveform or the visible muted microphone reveals all three buttons. The saved position is always the position of the waveform. The stop button calls `tray::stop_and_open_meeting`, like **Stop recording** in the menu bar. So the meeting opens, and the overlay hides through `announce`.
- **Mute is only in Earshot Notes.** `set_recording_muted` turns a switch that only the **Me** pipeline reads. The pipeline then sends silence of the same length, so transcript times stay exact. The system input volume never changes. The menu bar and the main window say when the microphone is muted. Each recording starts unmuted, and turning off **Show recording overlay** turns mute off.
- **Placement works in points.** Each screen reports pixels at its own scale. A saved position whose middle is on no connected screen goes back to the right edge of the main screen. After a drag, `shape::snap_to_side` moves the panel to the nearer side, left or right, of the screen that it is on. It keeps the entire panel inside the work area, so the buttons always fit.
- **`contentProtected` is on,** but ScreenCaptureKit can still capture the panel. So no text in the app says that a screen share hides it.
- **The overlay window has its own capability,** `src-tauri/capabilities/overlay.json`, with only event listening and dragging.

## Recording calls automatically

When **Record calls automatically** is on (`record_calls` in `settings`), a call in Zoom, Slack, Discord, Microsoft Teams, or FaceTime starts a recording, and the end of the call stops it (#28, #273). **When a call starts** (`call_start` in `settings`) chooses one of two ways. The app can ask you first, which is the default. Or it can record at once (#207).

- **How the app finds a call:** Core Audio lists every process that uses audio. `kAudioProcessPropertyIsRunningInput` tells which of them capture sound. `macos_audio::mic_users` reads that list and the input state of each process. The app names a process after the outermost `.app` in the path of its program, which it reads with `proc_pidpath`. So a helper inside a different app, such as the audio service of Slack or of a browser, gets the name of that app. Launch Services cannot name these helpers, because their app starts them directly.
- **The rules:** `call_detection::Detector` has no side effects, and the code gives it the time. A call starts when a call app holds the microphone for 3 seconds. `CALL_APPS` lists the call apps by bundle ID. A process counts when its bundle ID is a listed ID, or starts with a listed ID and a dot. So the helpers of Slack and Discord count, such as `com.tinyspeck.slackmacgap.helper`. FaceTime holds the microphone in the system service `avconferenced`, so the list has `com.apple.avconferenced`. Each call gets the name in the list, so a notification says "FaceTime call". All other apps never count, browsers included. The call ends 5 seconds after that app quits or lets go. So a short release, such as a change to a different microphone, does not end it.
- **The runner:** `call_detection::Runner` is a thread. It reads the list of apps every 2 seconds (`READ_EVERY`). It also reads the list at once for a recheck, and at the next time limit. macOS does not tell the app when an app starts or stops the use of the microphone (#271). So the runner must read the list again and again. A call starts about 5 seconds after its app takes the microphone, and stops about 7 seconds after the app lets go. It drives `call_detection::Follow`, which also has no side effects. `Follow` reads `call_start` when each call starts. To record, the runner makes a meeting with no title through `commands::recording::record_new_meeting`, the same as the menu bar. So the summary names it like any other meeting. A call during a recording that you started records nothing new.
- **To ask first:** the app shows a notification with **Record** and **Not now**. It records only if you choose **Record**. Each question has the identifier `earshot-call-<watch start>-N`, so an identifier is never used two times. The app takes the question back, and records nothing, in three cases: nobody answers within 15 seconds (`ASK_FOR`), the call ends first, or the watch stops. An answer to a question that is closed does nothing. So a late **Record** never records a later call. After **Not now**, or a question with no answer, the app does not ask again during that call. When notifications are off, macOS drops the question. So the call is not recorded, and Settings tells you why.
- **To record at once:** the recording starts at once. Then a notification tells you.
- **To stop:** `commands::recording::stop_meeting` stops the recording only if it still belongs to the meeting of the call. It checks this while the recorder is locked. If you stop the recording, or start a different one, in the 5 seconds after the call let go, the call stops nothing. The stop goes through the same `stopped_recording` as **Stop recording**. So **Summarize a meeting when I stop recording** applies. When the stop ends a recording, a notification names the app, for example "Stopped recording: Zoom call ended". It has no buttons.
- **Notifications:** `macos_audio::notify` and `macos_audio::ask` use `UNUserNotificationCenter`. Answers get to the runner through `macos_audio::NotificationAnswers`. That is one receiver for the whole process. The watch holds it, and it stops before the runner. Both calls wait up to 2 seconds for macOS to accept the notification. If macOS refuses, they write the reason to the log. Each question also writes the notification settings of the app to the log. Accepted does not mean shown: Focus or the alert style can still hide it. When you turn the setting on, the app asks for permission one time. `notification_permission` lets Settings show a warning while permission is denied or not given yet. Outside an app bundle, as in tests and `npm run tauri dev`, no notification shows, because the notification center crashes a process that is not bundled. There, a question never records.
- **The setting:** `set_record_calls` saves the setting, then starts or stops the watch with `call_detection::sync`. If the watch cannot start, the app saves the setting as off again. When you turn the setting off, a recording that runs continues. If **Stop recording when a call ends** is on, the watch keeps running during that recording. So the end of its call still stops it.

## Stopping a recording you started when its call ends

When **Stop recording when a call ends** is on, a call also stops a recording that you started (#248). The setting is `stop_when_call_ends` in `settings`. It is on by default, and the app stores `off` only when you turn it off. This works when **Record calls automatically** is on, and when it is off.

- **The watch:** `call_detection::sync` runs the watch while `call_detection::watch_wanted` says so. That is while **Record calls automatically** is on, or while a recording runs with this setting on. `commands::recording::start` and `stopped_recording` call `sync` on the group of threads for slow work. The thread of the watch starts and stops recordings itself, and to stop the watch, the app waits for that thread. When the watch already runs, `sync` makes the runner list the apps again. So a recording that starts during a call finds the call.
- **Which call:** during the recording, the first call app that holds the microphone for 3 seconds is the call of that recording (`Follow::follow_your_recording`). The same rules as above apply, so only a call app can be the call. If no call app does this, as in a meeting in a room, the recording never stops by itself. If you start a recording while a call holds the microphone, the recording belongs to that call. If you start a recording in the 5 seconds after a call let go, it does not.
- **When it stops:** 5 seconds after the call app quits or lets go of the microphone, through `stop_meeting`. This is the same as for a call that started the recording. A short release, such as a change to a different microphone, does not stop it.
- **When the setting is off:** a recording that you started never stops by itself. `Follow` reads the setting again when the call ends. So if you turn it off during a call, the recording continues. A recording that a call started still stops when its call ends.

## Quitting

**Quit** in the menu bar or in the app menu calls `app.exit(0)`. Then `RunEvent::Exit` frees everything native, in order. If a model is still loaded when the app closes, the Metal part of ggml crashes the app.

```mermaid
sequenceDiagram
    autonumber
    participant Exit as RunEvent::Exit
    participant Rec as recording::stop_recording
    participant TW as TranscriptionWorker
    participant MW as ModelWorker

    Exit->>Exit: stop watching for calls
    Exit->>Rec: stop any recording<br/>(drop captures, join pipelines, set ended_at)
    Exit->>TW: shutdown (up to 3 s):<br/>skip queued jobs, free Whistle and Whisper
    Exit->>MW: shutdown (up to 3 s):<br/>cancel the running job, free the model
    Note over Exit: The process exits
```

A quit calls `recording::stop_recording` directly, not `commands::recording::stop`, because there is no window or menu left to update.

## Exporting

You can export one meeting, the selected meetings, or all meetings. All three use the same code to write the Markdown. Each command opens its own dialog from Rust and returns null when you cancel. An export to a folder never writes over a file.

```mermaid
flowchart LR
    one["Export one meeting<br/>(MeetingView)"] --> exportOne["export_meeting"] --> savePath["Save dialog<br/>(suggested: export::file_name)"]
    many["Export selected<br/>(sidebar)"] --> exportMany["export_meetings(ids)"] --> folder["Folder dialog"]
    all["Export all<br/>(Settings)"] --> exportAll["export_meetings(null)"] --> folder
    savePath --> render
    folder --> render
    render["export::render_meeting<br/>YAML front matter, then Title,<br/>Summary, My notes, Chat, Transcript;<br/>headings moved down a level;<br/>citations as [hh:mm:ss] or [My notes];<br/>times in the system time zone"]
    render --> write["Folder exports never overwrite:<br/>a numeric suffix is added"]
```

**Copy** in the **Summary** tab copies only the summary. The window does this without a dialog or a command of its own. It reads the meeting with `get_meeting`, then writes HTML and Markdown to the clipboard (`src/features/summary/summaryCopy.tsx`).

## The network boundary

The window cannot use the network. Only the Rust core can, for two things that you start. Links to Hugging Face and to release pages open in your browser, and the app does not fetch them.

```mermaid
flowchart TB
    subgraph webview["Webview"]
        page["React app"]
        csp["CSP: default-src 'self';<br/>connect-src ipc: only"]
    end
    subgraph rust["Rust core (ureq)"]
        dl["models::download<br/>only pinned registry URLs,<br/>started by you"]
        upd["updates::check<br/>GitHub latest release,<br/>when you press the button"]
    end
    open["Opened in your browser,<br/>not fetched by the app:<br/>a model's Hugging Face page,<br/>a release page built from the version"]
    page -. "blocked" .-> internet(["Internet"])
    dl --> internet
    upd --> internet
    page --> open
```

Logs stay on the Mac. They never hold the text of transcripts, notes, or summaries.

## Packaging

```mermaid
flowchart LR
    subgraph sources["Inputs"]
        fetch["scripts/fetch-native.sh<br/>pinned libcactus.a, whistle.cact,<br/>test models"]
        buildW["scripts/build-whisper.sh<br/>whisper.cpp at a pinned commit,<br/>own ggml, only earshot_whisper_*<br/>exported"]
        cargo["cargo: Rust core,<br/>llama.cpp (Metal) via llama-cpp-2,<br/>sherpa-onnx (static, from the pinned<br/>release in src-tauri/vendor),<br/>macos-audio (Objective-C)"]
        vite["vite build: index.html<br/>and overlay.html"]
        notices["scripts/generate-notices.sh"]
    end
    subgraph app["Earshot Notes.app"]
        bin["Contents/MacOS: the app binary<br/>Rust core + Cactus engine (static)<br/>+ llama.cpp + sherpa-onnx"]
        fw["Frameworks/libearshot_whisper.dylib<br/>opened with dlopen on first use"]
        res["Resources/models/whistle.cact<br/>Resources/licenses/"]
        web["bundled web assets"]
    end
    fetch --> bin
    fetch --> res
    buildW --> fw
    cargo --> bin
    vite --> web
    notices --> res
    app --> sign["scripts/build-macos.sh<br/>sign (hardened runtime), notarize,<br/>staple, DMG, Gatekeeper check"]
```

whisper.cpp and llama.cpp each include ggml. Two copies cannot be linked into one program. So whisper.cpp is a separate dynamic library that shows only the C interface of Earshot Notes.

## Where the code is

| Concern | Code |
|---|---|
| Startup, commands list, quitting | `src-tauri/src/lib.rs`, `src-tauri/src/startup/` |
| Menu bar | `src-tauri/src/tray.rs` |
| Recording calls automatically | `src-tauri/src/call_detection.rs`, `src-tauri/src/call_detection/`, `src-tauri/crates/macos-audio` |
| Window and Dock icon | `src-tauri/src/window.rs`, `src-tauri/crates/macos-audio` |
| Recording overlay | `src-tauri/src/overlay.rs`, `src-tauri/src/overlay/`, `src/features/overlay/`, `overlay.html` |
| Export | `src-tauri/src/export.rs`, `src-tauri/src/commands/export.rs`, `src-tauri/src/store/export.rs` |
| Update check | `src-tauri/src/updates.rs`, `src-tauri/src/commands/updates.rs` |
| Content Security Policy, bundle | `src-tauri/tauri.conf.json` |
| Build and release | `scripts/build-macos.sh`, `docs/building.md` |
