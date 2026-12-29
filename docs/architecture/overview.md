# Architecture overview

[Architecture overview for developers](README.md)

Earshot Notes records both sides of a meeting and turns the speech into text. Then a local AI can write a summary and answer questions. All of it happens on your Mac. These diagrams show the parts of the app and how they work together. You do not need to know how to code to read them.

## Everything happens on your Mac

Sound comes in from two places: your microphone and the sound that your Mac plays. Text, notes, and summaries go into one folder on your Mac. The app uses the internet only when you start a model download or press **Check for updates**.

![Earshot Notes runs on your Mac. It takes in your microphone and the sound of the call, and saves everything to a folder on your Mac. It goes to the internet only when you ask it to download a model or check for updates.](overview/big-picture.svg)

Solid lines happen in every meeting. Dashed lines happen only sometimes. Red dashed lines leave your Mac, and only when you ask.

Three rules shape the design:

- **Your Mac only.** The app keeps sound, text, and AI on your Mac. It uses the internet only for two things that you start. If you turn on access for AI apps, the apps that you connect can read your meetings, and may send them on.
- **One owner for each engine.** Each speech engine and the language model belong to one worker. Two workers never share one.
- **Meeting text is data.** The AI reads the transcript as data, not as orders. The window shows AI output as plain text, never as a web page.

## Inside the app: a window and an engine

The window shows things and takes your clicks. The engine does the slow work. They talk only through one messenger.

![The app has two halves. The window shows things. The engine does the work with four workers that save to one database. A messenger carries requests down and live updates up.](overview/inside-the-app.svg)

- The window never does heavy work. So it does not freeze while the app records or the AI writes.
- Each worker owns one job and one engine. Only the Transcriber touches the speech engines. Only the AI helper touches the language model.
- The window can not use the internet. A security rule in the app blocks it.
- Every request from the window goes through one folder, `src/lib/api/`. A test checks that the names on both sides match.

Code: `src/lib/api/`, `src-tauri/src/lib.rs`, `src-tauri/src/events.rs`

## The life of one meeting

This is what you see as a user. The next diagrams show each stage in more detail.

![A meeting moves through three stages. Before: you or a call start a recording. During: the app listens, cuts speech into pieces, and turns it into text. After: the AI writes a summary, answers questions, and you can search and export.](overview/a-meeting.svg)

- A recording can start in three ways: you press Start, you make a new meeting, or a call app starts to use the microphone.
- The transcript fills in while people talk. You do not wait until the end.
- Your notes are part of the input. The AI uses them as the outline of the summary.
- While a meeting records, a small waveform at the edge of the screen moves when someone talks. It shows the louder side. Click it to open the window, or move the pointer over it to mark an important moment, mute your microphone in Earshot Notes, or stop the recording.
- A mark covers what people said in the 30 seconds before it. The transcript and exports show those lines in bold. The Marks tab lists every mark of the meeting.
- You can correct a transcript line or a summary. The app keeps the original text of a line, and you can go back to the summary before your edit.

Code: `src/features/`, `src-tauri/src/overlay/`

## How sound becomes a line of text

Each side of the call has its own path. Both paths join at one Transcriber, which handles one piece of speech at a time.

![Each side of the call is tidied and cut into pieces at pauses. One transcriber turns each piece into text, cleans it, names the speaker, fixes known words, checks for echo, saves it, and shows it live.](overview/recording.svg)

- The two sides stay apart the whole way. That is how the transcript knows which lines are yours ("Me") and which lines are the other people's ("Them").
- If the computer falls behind, the listeners drop a little sound. They never wait, so the recording never stops.
- Whistle comes with the app. Whisper is a larger, optional download. If Whisper does not load, the app uses Whistle.
- The preview shows words while someone still talks. The app never saves it, so it never gets into a summary or an export.

Code: `src-tauri/src/recording.rs`, `src-tauri/src/audio/`, `src-tauri/src/chunker.rs`, `src-tauri/src/transcribe/`, `src-tauri/src/store/transcribed.rs`, `src-tauri/src/speakers/`

## Why your side does not repeat the other side

Without headphones, your microphone also hears the other people. Their words would come back a second time as yours. The app compares text, not sound, to find these copies.

![Without headphones, your microphone hears the other person through the speakers. The app compares the text of both sides and drops the repeated words from your side.](overview/echo.svg)

- The app drops a Me line when most of its words (70% of 3 or more) match a Them line from within 2 seconds.
- When only part of a Me line is a copy, the app removes that part and keeps the rest.

Code: `src-tauri/src/transcribe/echo.rs`, `src-tauri/src/store/transcribed.rs`

## How the app tells the other people apart by voice

This is off until you turn on Group speakers by voice. It works only while the app reads speaker names from Zoom or Slack, because those names tell you which group is which person.

![While a meeting records, the app makes a voiceprint of each Them line and keeps it for about one day. After you press Stop, it groups the voiceprints by voice, names each group, and then writes the summary. You can rename a speaker at any time.](overview/voices.svg)

- The voiceprint comes from the sound that the Transcriber already has. The app saves no audio for it.
- The app deletes each voiceprint about one day after its meeting starts. If the app is closed then, it deletes the voiceprint the next time it opens. It deletes all of them when you turn the setting off. It never exports or logs them. If you continue without your meetings, the locked copy keeps its encrypted voiceprints until you restore or delete it.
- A name from Zoom or Slack never changes, and a name that you typed never changes. The app labels only lines with no name, or lines that it labeled before.
- A meeting that you stop and start again is grouped as one meeting.

Code: `src-tauri/src/voices/`, `src-tauri/src/startup/transcription.rs`

## How summaries and answers are written

One AI helper runs one language model on your Mac. It does one job at a time: a summary or a question.

![Three things can ask the AI helper for work. It does one job at a time with one language model on your Mac. A summary takes a snapshot, condenses if too long, writes, and saves. A chat answer labels sources, keeps the best matches if too long, writes with citations, and saves.](overview/the-ai.svg)

- The model needs a lot of memory. So it loads only when a job needs it, and it leaves after a time that you set.
- Each job uses a snapshot of the meeting. Changes that you make while it runs do not get into it.
- When a meeting is too long for the model, a summary condenses it in parts first. Chat picks the lines that best match your question.
- Chat answers come from the transcript and your notes, never from the summary. Each citation is a button that goes to the line.

Code: `src-tauri/src/llm/worker.rs`, `src-tauri/src/summarize/`, `src-tauri/src/chat/`

## Where your data lives

Everything that Earshot Notes keeps is in one folder on your Mac. Most of it is in one encrypted database file.

![Everything is in one folder on your Mac. One encrypted database holds meetings and everything that belongs to them, plus settings, the model list, and a search index. Model files and kept audio sit beside it. The Whistle speech model ships inside the app.](overview/storage.svg)

- A meeting owns its notes, transcript, marks, summaries, and chat. When you delete a meeting, all of these go with it.
- Search looks at titles, notes, the newest summary, and the transcript at the same time. It shows where each meeting matched. It ignores capital letters and accents.
- The app keeps one log file of at most 1 MB. The log never holds the words of your meetings.
- Voiceprints for Group speakers by voice stay in the database for about one day. If the app is closed then, it deletes them the next time it opens. A locked copy keeps them, encrypted, until you restore or delete it.
- macOS keeps the key of the database, and gives it only to Earshot Notes. If the key is gone, your recovery key opens the database.
- The recordings folder is not encrypted, so that you can play the files in other apps.
- If you turn on access for AI apps, the apps that you connect can read your notes, summaries, and transcripts. They can't change them. Those apps may send what they read to their own AI provider. The access is off until you turn it on.

Code: `src-tauri/src/store/`, `src-tauri/src/vault/`, `src-tauri/migrations/`

## How the app records calls by itself

This is off until you turn on Record calls automatically. Then the app checks every 2 seconds which apps use the microphone.

![When a call app holds the microphone for 3 seconds, the app either asks you or starts recording at once. When the call app lets go for 5 seconds, the recording stops, and a summary can follow.](overview/calls.svg)

- Only known call apps count: Zoom, Slack, Discord, Microsoft Teams, and FaceTime. A web browser never counts.
- If you press Not now, or you do not answer within 15 seconds, the app records nothing for that call.
- The same end-of-call rule can also stop a recording that you started yourself. You can turn that off.

Code: `src-tauri/src/call_detection.rs`, `src-tauri/crates/macos-audio/`

## Starting up, and shutting down in a safe order

The app runs in the menu bar. When you close the window, the app keeps running, so a recording continues.

![At start the app opens the database, closes cut-off recordings, loads the speech model, starts the AI helper, shows the menu bar icon, and shows the window. At quit it stops the call watch and recording, then frees the speech models and the AI model before it closes.](overview/start-and-quit.svg)

- The app opens the database first. The window shows your meetings only after that. The first start after an update from version 0.6.1 or older also encrypts the database.
- If the speech model does not load, the rest of the app still works. Only recording is not available.
- At quit, the app frees each model before it closes. If a model is still in the GPU when the app closes, the app crashes.

Code: `src-tauri/src/lib.rs`, `src-tauri/src/tray.rs`, `src-tauri/src/window.rs`

## What is inside the app you install

Each outside part is pinned to an exact version and checked by its checksum. Nothing changes without a reviewed change to the code.

![Three inputs are built into the app: the Rust engine with the window, the separate Whisper library, and pinned model files. Apple signs and checks the app, and it ships as a disk image.](overview/the-download.svg)

- Whisper is a separate file inside the app. Whisper and llama.cpp each contain the same base library, and one program can not hold two copies of it.
- sherpa-onnx is built into the app program. The voice model that it runs is a download, like Whisper.
- Apple notarizes each release. So macOS opens it without a warning.

Code: `scripts/fetch-native.sh`, `scripts/build-whisper.sh`, `scripts/build-macos.sh`, `docs/building.md`

## Words on this page

| Word | Meaning |
|---|---|
| Tauri | The frame of the app. It joins a web page (the window) to a native program (the engine). |
| Rust | The language of the engine. It is fast and safe with memory. |
| React | The tool that builds the window, the part that you see and click. |
| Whistle | The speech-to-text model that comes with the app. It runs on the Cactus engine. |
| Whisper | A larger speech-to-text model from OpenAI. It is an optional download, and whisper.cpp runs it. |
| llama.cpp | The program that runs the language model for summaries and chat, on the GPU of the Mac (Metal). |
| sherpa-onnx | The program that runs the voice model, which makes voiceprints to group speakers. |
| Voiceprint | A list of numbers that describes the voice in one line. The app compares them to find the lines of one person. |
| GGUF | The file type of a language model. You can download one or add your own. |
| SQLite | A database that is one file on your Mac. Earshot Notes keeps it in earshot.db. |
| SQLCipher | A version of SQLite that encrypts the whole database file. |
| Recovery key | The key of your database in a form that you can save and type. It opens your meetings on a new Mac. |
| Hugging Face | A website that hosts AI model files. The app downloads from it only when you ask. |
| Thread | A worker inside the program that runs at the same time as the others. |

## Changing this page

`scripts/architecture/diagrams.ts` makes this page and the images in `overview/`. Do not edit them by hand. Change the script, then run `node scripts/architecture/diagrams.ts`.
