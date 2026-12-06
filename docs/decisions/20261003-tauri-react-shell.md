# Tauri 2 with a React UI as the app shell

- **Status:** Accepted
- **Date:** 2026-10-03

## Context

The app ships on macOS first. Later it must also run on Windows and Linux. Most of the hard work happens outside the window, in native code:

- It records audio.
- It transcribes the audio with Whistle, through a C API.
- It runs the AI model with llama.cpp.

The window itself is simple. It is an editor for documents, with lists and panels.

## Decision

Use Tauri 2. Tauri splits the app in two parts:

- A core, written in Rust, does the audio, the AI models, and the storage.
- A window, written in React and TypeScript, shows the app. It runs in the web view that the system already has.

## Alternatives considered

- **Native SwiftUI:** This looks and feels the most like a Mac app. It also makes it the easiest to record system audio. But for Windows and Linux, you must write the whole window again.
- **Electron:** It has good tools for all three systems. But the app is much larger (about 150 MB). Also, the AI models must run through Node add-ons.

## Consequences

- Rust calls the C APIs of Whistle and llama.cpp directly. No other runtime sits between them.
- All three systems share most of the code. Only two parts are different for each system: the recording of system audio, and the build of the native libraries.
- Each system shows the window with a different web view (WebKit, WebView2, and WebKitGTK). So the window can look a little different on each one. The UI tests run in jsdom, not in these web views. So you must check these differences yourself.
