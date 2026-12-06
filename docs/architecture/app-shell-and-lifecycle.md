# App shell and lifecycle

[Architecture overview](README.md)

Earshot Notes runs in the menu bar. The window can close while a recording continues, and quitting has to free the native models in a set order. This page covers startup, the menu bar and window, quitting, exporting, the network boundary, and how the app is packaged.

## Startup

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
    Tauri->>Store: open earshot.db, apply migrations
    Tauri->>Store: close_interrupted_recordings
    Tauri->>TW: spawn: load Whistle (app data copy, else bundled)
    Note over TW: If Whistle won't load, recording<br/>is unavailable, but the rest still works.
    Tauri->>Store: read transcription_model
    Tauri->>TW: preload(engine): load Whisper if chosen
    Tauri->>MW: spawn (no model loaded yet)
    Tauri->>Tauri: manage Store, Recorder, Recordings,<br/>Transcription, ModelWorker, Downloads, CallWatch
    Tauri->>Tray: create the menu bar icon and menu
    opt record_calls is on
        Tauri->>Tauri: start watching for calls (call_detection::sync)
    end
    alt opened at login
        Tauri->>Win: hide the Dock icon, stay in the menu bar
    else opened by you
        Tauri->>Win: show the window (it starts hidden)
    end
    Win->>Win: the page asks setup_complete<br/>and shows the setup checklist if not
```

## Menu bar and window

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

- **The page stays loaded while hidden**, so it keeps receiving events and reopens where it was.
- **The Dock icon** is shown and hidden only through `macos_audio::show_dock_icon` and `hide_dock_icon`, on the main thread. Tauri's activation policy redraws the whole menu bar.
- **Recording from the menu bar:** the toggle runs on the blocking pool. Starting creates an untitled meeting and records it, deleting the meeting again if recording can't start. Starting and stopping use the same `commands::recording::start` and `stop` as the window, which emit `recording:changed` and update the menu's status and icon. The window then opens the new meeting.
- **Recording a new meeting from the window:** with **Start recording when I create a new meeting** on (`record_new_meetings` in `settings`), **New meeting** opens the meeting and its `RecordingControls` starts recording once, as if you clicked **Start recording**, so progress and errors look the same. Unlike the menu bar, the window keeps the meeting when recording can't start, and starts nothing while another meeting is recording.
- **Summarizing when a recording stops:** stopping from the window or the menu bar goes through `commands::recording::stop`, which can summarize the meeting afterward, even with the window closed (see [the local AI model](local-ai-model.md)). Quitting doesn't.

## Recording calls automatically

With **Record calls automatically** on (`record_calls` in `settings`), a call in another app starts and stops a recording (#28). **When a call starts** (`call_start` in `settings`) chooses whether the call asks first, the default, or records right away (#207).

- **Detection:** Core Audio lists every process that uses audio, and `kAudioProcessPropertyIsRunningInput` says which ones are capturing. `macos_audio::MicUsersWatcher` listens to that list and to each process's input state, and `macos_audio::mic_users` reads it. A process is named after the outermost `.app` in its executable path, read with `proc_pidpath`, so a helper bundled inside another app, such as Slack's or a browser's audio service, is named after that app. Launch Services can't name these helpers, because their app starts them directly.
- **Rules:** `call_detection::Detector` is pure, with time passed in. Any app other than Earshot Notes, the system speech services, and the screen capture service (`replayd`, which opens the microphone alongside Slack) that holds the microphone for 3 seconds starts a call. The call ends 5 seconds after that app quits or lets go, so a brief release, such as a switch to another microphone, keeps it going.
- **Runner:** `call_detection::Runner` is a thread that wakes on a change, an answer, or the next deadline, so it never polls. It drives `call_detection::Follow`, which is pure like the detector and reads `call_start` as each call starts. Recording creates an untitled meeting through the same `commands::recording::record_new_meeting` as the menu bar, so summarizing names it like any other meeting. A call during a recording you started records nothing.
- **Asking first:** the call shows a notification with **Record** and **Not now**, identified as `earshot-call-<watch start>-N` so an identifier is never reused, and records only on **Record**. The question is taken back, and nothing records, when no one answers within 15 seconds (`ASK_FOR`), when the call ends first, or when watching stops. An answer to a question that's no longer open does nothing, so a late **Record** never records a later call. **Not now** and an unanswered question don't ask again during that call. When notifications are off, macOS drops the question, so the call goes unrecorded, and Settings says why.
- **Recording right away:** the recording starts at once, then a notification says so.
- **Stopping:** `commands::recording::stop_meeting` stops the recording only if it still belongs to the call's meeting, checked under the recorder's lock. If you stop the recording, or start another one, in the 5 seconds after the call let go, the call stops nothing. It goes through the same `stopped_recording` as **Stop recording**, so **Summarize a meeting when I stop recording** applies. When the stop ends a recording, a notification names the app, such as "Stopped recording: Zoom call ended". It has no buttons.
- **Notifications:** `macos_audio::notify` and `macos_audio::ask` use `UNUserNotificationCenter`. Answers reach the runner through `macos_audio::NotificationAnswers`, a process-wide receiver that the watch holds and that stops before the runner. Both wait up to 2 seconds for macOS to accept the notification and log its reason when it refuses, and each question logs the app's notification settings. Accepted isn't the same as shown: Focus or the alert style can still hide it. Turning the setting on asks for permission once, and `notification_permission` lets Settings warn while it's denied or not given yet. Outside an app bundle, as in tests and `npm run tauri dev`, no notification shows, because the notification center aborts an unbundled process. There, asking first never records.
- **The setting:** `set_record_calls` saves the setting, then starts or stops the watch with `call_detection::sync`. A watch that can't start saves the setting as off again. Turning the setting off leaves a running recording alone. The watch keeps running during that recording if **Stop recording when a call ends** is on, so its call still stops it.

## Stopping a recording you started when its call ends

With **Stop recording when a call ends** on (`stop_when_call_ends` in `settings`, on by default, stored as `off` only when you turn it off), a call also stops a recording you started (#248). This works whether **Record calls automatically** is on or off.

- **The watch:** `call_detection::sync` runs the watch while `call_detection::watch_wanted` says so: while **Record calls automatically** is on, or while a recording runs with this setting on. `commands::recording::start` and `stopped_recording` call it on the blocking pool, because the watch's own thread starts and stops recordings, and stopping the watch joins that thread. When the watch already runs, `sync` makes the runner list the apps again, so a recording that starts during a call finds it.
- **Which call:** the first app that holds the microphone for 3 seconds during the recording, under the same rules as above, is that recording's call (`Follow::follow_your_recording`). Earshot Notes and the excluded system services never are. With no such app, as in a meeting in a room, the recording never stops on its own. A recording you start while a call holds the microphone becomes that call's recording. A recording you start in the 5 seconds after a call let go doesn't.
- **When it stops:** 5 seconds after the call app quits or lets go of the microphone, through `stop_meeting`, as for a call that started the recording. A brief release, such as a switch to another microphone, keeps it going.
- **The setting off:** a recording you started never stops on its own. `Follow` reads the setting again when the call ends, so turning it off during a call keeps the recording. A recording that a call started still stops when its call ends.

## Quitting

**Quit** in the menu bar or the app menu calls `app.exit(0)`. `RunEvent::Exit` then frees everything native in order, because ggml's Metal backend aborts the process at exit while a model is loaded.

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

Quitting calls `recording::stop_recording` directly rather than `commands::recording::stop`, since there's no window or menu left to update.

## Exporting

```mermaid
flowchart LR
    one["Export one meeting<br/>(MeetingView)"] --> savePath["pickSavePath<br/>(suggested: export_file_name)"] --> exportOne["export_meeting"]
    many["Export selected<br/>(sidebar)"] --> folder["pickFolder"] --> exportMany["export_meetings(ids)"]
    all["Export all<br/>(Settings)"] --> folder2["pickFolder"] --> exportAll["export_meetings(null)"]
    exportOne --> render
    exportMany --> render
    exportAll --> render
    render["export::render_meeting<br/>YAML front matter, then Title,<br/>Summary, My notes, Chat, Transcript;<br/>headings moved down a level;<br/>citations as [hh:mm:ss] or [My notes];<br/>times in the system time zone"]
    render --> write["Folder exports never overwrite:<br/>a numeric suffix is added"]
```

## The network boundary

```mermaid
flowchart TB
    subgraph webview["Webview"]
        page["React app"]
        csp["CSP: default-src 'self';<br/>connect-src ipc: only"]
    end
    subgraph rust["Rust core (ureq)"]
        dl["models::download<br/>only pinned registry URLs,<br/>started by you"]
        upd["updates::check<br/>GitHub latest release,<br/>when you press the button;<br/>refused while updates::ENABLED is false"]
    end
    open["Opened in your browser,<br/>not fetched by the app:<br/>a model's Hugging Face page,<br/>a release page built from the version"]
    page -. "blocked" .-> internet(["Internet"])
    dl --> internet
    upd --> internet
    page --> open
```

Logs stay on the Mac, and never include transcript, notes, or summary text.

## Packaging

```mermaid
flowchart LR
    subgraph sources["Inputs"]
        fetch["scripts/fetch-native.sh<br/>pinned libcactus.a, whistle.cact,<br/>test models"]
        buildW["scripts/build-whisper.sh<br/>whisper.cpp at a pinned tag,<br/>own ggml, only earshot_whisper_*<br/>exported"]
        cargo["cargo: Rust core,<br/>llama.cpp (Metal) via llama-cpp-2,<br/>macos-audio (Objective-C)"]
        vite["vite build: index.html only"]
        notices["scripts/generate-notices.sh"]
    end
    subgraph app["Earshot Notes.app"]
        bin["Contents/MacOS: the app binary<br/>Rust core + needle (static)<br/>+ llama.cpp"]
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

whisper.cpp and llama.cpp each include ggml, and two copies can't be linked into one binary. That's why whisper.cpp is a separate dynamic library that exports only Earshot's C interface.

## Where the code is

| Concern | Code |
|---|---|
| Startup, commands list, quitting | `src-tauri/src/lib.rs` |
| Menu bar | `src-tauri/src/tray.rs` |
| Recording calls automatically | `src-tauri/src/call_detection.rs`, `src-tauri/crates/macos-audio` |
| Window and Dock icon | `src-tauri/src/window.rs`, `src-tauri/crates/macos-audio` |
| Export | `src-tauri/src/export.rs`, `src-tauri/src/commands/export.rs`, `src-tauri/src/store/export.rs` |
| Update check | `src-tauri/src/updates.rs`, `src-tauri/src/commands/updates.rs` |
| Content Security Policy, bundle | `src-tauri/tauri.conf.json` |
| Build and release | `scripts/build-macos.sh`, `docs/building.md` |
