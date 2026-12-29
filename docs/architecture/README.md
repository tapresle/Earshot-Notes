# Architecture

Earshot Notes is a macOS app that lives in the menu bar. It records both sides of a meeting: your voice and the voices of the other people. It turns both into text on your Mac. Then a local AI model can summarize the meeting and answer your questions about it. Earshot Notes sends nothing off your Mac, with exceptions that you start yourself: the model downloads and the check for updates. If you turn on access for AI apps, the apps that you connect can read your meetings, and may send them on.

For a plain-language version with diagrams, for readers who do not write code, see the [architecture overview](overview.md).

This page shows the big picture. Each part of the app has its own page:

| Page | Covers |
|---|---|
| [Recording and transcription](recording-and-transcription.md) | Audio capture, the per-source pipeline, speech segmentation, Whistle and Whisper, echo and vocabulary correction, grouping speakers by voice |
| [Local AI model](local-ai-model.md) | `ModelWorker`, keeping the model loaded, summaries with condensing, chat with citations |
| [Models and downloads](models-and-downloads.md) | The pinned registry, verified downloads, GGUF import, choosing the summary and transcription models |
| [Storage](storage.md) | The SQLite schema, full-text search, settings, files on disk, and the read-only access of AI apps |
| [User interface](user-interface.md) | The React app, `src/lib/api/`, commands and events, and the fake backend used by tests and screenshots |
| [App shell and lifecycle](app-shell-and-lifecycle.md) | Startup, the menu bar and window, the recording overlay, quitting safely, and the network boundary |

## System context

This diagram shows what Earshot Notes talks to. Solid lines happen on every recording. Dashed lines happen only when you ask.

```mermaid
flowchart LR
    user(["You"])
    subgraph mac["Your Mac"]
        app["Earshot Notes"]
        mic["Microphone<br/>(your side)"]
        out["System audio output<br/>(the call's other side)"]
        disk[("App data folder<br/>database, models,<br/>kept audio")]
        exportdir[("Folder you choose<br/>Markdown exports")]
        tcc["macOS privacy settings<br/>microphone and<br/>system audio access"]
    end
    aiapp["AI app that you connect<br/>starts earshot mcp"]
    hf["Hugging Face<br/>pinned model files"]
    gh["GitHub API<br/>latest release"]

    user -- "record, take notes,<br/>summarize, ask" --> app
    mic --> app
    out --> app
    app <--> disk
    app --> exportdir
    app -. "permission checks" .-> tcc
    disk -. "read-only, while<br/>access is on" .-> aiapp
    app -. "download a model<br/>(you start it)" .-> hf
    app -. "Check for updates<br/>(you press it)" .-> gh
```

## Containers

The app is one Tauri 2 process with two halves. (An AI app that you connect starts a second, small process of the same program. See [Access for AI apps](storage.md#access-for-ai-apps).) The window is a React app that runs in the system webview. The core, written in Rust, does the work. The window asks the core to do things through commands. The core tells the window about changes through events. The core does slow work on threads of its own, so the window never freezes.

```mermaid
flowchart TB
    subgraph webview["Webview: React 19 + TypeScript (src/)"]
        ui["Feature components<br/>meetings, notepad, transcript,<br/>summary, chat, settings, setup"]
        overlayui["features/overlay<br/>the recording overlay window"]
        api["src/lib/api/<br/>the only caller of commands"]
        ui --> api
        overlayui --> api
    end

    subgraph core["Rust core (src-tauri/src/)"]
        commands["commands::*<br/>thin Tauri command handlers"]
        recording["recording + audio + chunker<br/>capture and segment speech"]
        transcribe["transcribe::worker<br/>TranscriptionWorker thread"]
        llmworker["llm::worker<br/>ModelWorker thread"]
        summarize["summarize"]
        chat["chat"]
        models["models<br/>registry, downloads, import"]
        export["export"]
        shell["tray, window, overlay, updates"]
        calls["call_detection<br/>starts and stops recordings<br/>with your calls"]
        marks["marks<br/>marked moments"]
        corrections["corrections<br/>edits to transcript lines"]
        vault["vault<br/>database key, encryption,<br/>recovery, locked meetings"]
        mcp["mcp<br/>read-only server for AI apps,<br/>in its own process"]
        speakers["speakers<br/>names from Zoom and Slack"]
        voices["voices<br/>voiceprints and groups"]
        store["store::Store<br/>one SQLite connection behind a mutex"]
    end

    subgraph native["Native libraries"]
        cactus["Cactus engine<br/>Whistle model (static, bundled)"]
        whisper["libearshot_whisper.dylib<br/>whisper.cpp (dlopen)"]
        llama["llama.cpp via llama-cpp-2<br/>Metal"]
        macaudio["macos-audio crate<br/>Core Audio tap, permissions,<br/>microphone users, notifications,<br/>keychain, login item, Dock icon"]
        sherpa["sherpa-onnx (static)<br/>CAM++ voice model"]
    end

    db[("earshot.db<br/>(encrypted)")]

    api -- "invoke(command)" --> commands
    commands -- "emit(event)" --> api
    commands --> recording
    commands --> llmworker
    commands --> models
    commands --> export
    commands --> shell
    commands --> store
    recording --> transcribe
    recording --> macaudio
    transcribe --> cactus
    transcribe --> whisper
    transcribe --> store
    transcribe --> speakers
    transcribe --> voices
    voices --> sherpa
    voices --> store
    commands --> voices
    llmworker --> summarize
    llmworker --> chat
    llmworker --> llama
    summarize --> store
    chat --> store
    export --> store
    calls --> commands
    calls --> macaudio
    commands --> marks
    commands --> corrections
    export --> marks
    corrections --> store
    commands --> vault
    vault -- "opens with the key" --> store
    vault --> macaudio
    mcp -- "reads" --> store
    mcp -- "key and permission" --> vault
    store --> db
```

## Threads

Each long job has one thread that owns it. So the window never waits for audio, for transcription, or for the model. The table lists each thread, with its name in the code.

| Thread (name in code) | Started by | Owns | Talks to |
|---|---|---|---|
| Main (Tauri event loop) | the app | the window, the tray, synchronous commands | everything, through managed `Arc` state |
| `open-meetings` | `startup::meetings::open_meetings`, at app start, and again from the screens that show when the database does not open | opening the database, and its first encryption; it ends when the database is open or cannot open | `Vault`, `vault:changed` events; then the main thread starts the workers |
| Blocking pool | `commands::blocking` (`spawn_blocking`) | `async` commands that touch the database, disk, or another thread | `Store`, workers |
| `mic-capture` | `audio::mic::start` | the cpal input stream | its pipeline, through a bounded channel |
| Core Audio's tap callback, and `system-audio-follower` | `audio::system::start` | the system audio tap; the follower rebuilds it when the output device changes | its pipeline, through a bounded channel |
| `audio-pipeline-Me`, `audio-pipeline-Them` | `recording::start_recording` | downmix, resampling to 16 kHz, `Chunker` | `TranscriptionWorker::submit`, the kept-audio writer |
| `kept-audio-writer`, one per source | `recordings::KeptAudio::spawn` | a WAV file, when **Keep audio recordings** is on | the disk |
| `transcription` | `TranscriptionWorker::spawn` | Whistle, Whisper when chosen, and the voice model while **Group speakers by voice** is on; after a stop, it runs the grouping job and queues the summary | `Store::insert_transcribed_segment`, `transcript:*` and `voice:groups` events |
| `model-worker` | `ModelWorker::spawn` | the loaded llama.cpp model (`llm::resident::Resident`) | `summary:*` and `chat:*` events, `Store` |
| `model-download`, plus a body reader | `models::manager::Downloads::start` | one download at a time, of any kind | `model:download-*`, `transcription:download-*`, or `voice:download-*` events |
| `call-detection` | `call_detection::watch`, through `call_detection::sync`, while **Record calls automatically** is on or a recording can stop when its call ends | the list of apps that use the microphone, read every 2 seconds | `commands::recording`, to start and stop recordings; notifications through `macos_audio` |
| `speaker-names` | `speakers::Poller::spawn`, through `watch_speakers` in `src-tauri/src/startup/speaker_names.rs`, at app start | the windows of Zoom and Slack, read once a second through Accessibility while a recording runs and a speaker setting is on | `SpeakerNames`, which the transcription callback reads to name **Them** lines |
| `voiceprint-cleanup` | `voices::cleanup::spawn`, at app start | the hourly check that deletes the voiceprints of meetings that started more than a day ago | `Store` |
| `overlay-position` | `overlay::create`, at app start | the saved position of the recording overlay: once the drags stop, it snaps the overlay to the nearer side, left or right, and saves the position | `Store` |

The threads that capture audio never wait. If the queue to the next step is full, they drop that piece of audio (`try_send`).

## Principles that shape the design

- **Offline by default.** The window cannot use the network: its Content Security Policy blocks all requests. Only the Rust core uses the network, and only for two things that you start: to download a pinned model file, and to check for a new release.
- **One owner for each native model.** The Cactus engine has one model for the whole process, and two threads cannot use it at the same time. Also, if a model is still loaded when the app closes, the Metal part of ggml crashes the app. So each engine lives on one thread. When you quit, the app frees each model before it closes.
- **Short commands.** A command reads its input and calls a module. The modules hold the logic, so tests can check them without Tauri.
- **Text from outside stays data.** The text of transcripts and notes goes into prompts as data, not as instructions. The window shows what the model writes as Markdown, never as HTML. So the model cannot add markup to the page.
