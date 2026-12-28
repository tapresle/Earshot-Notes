# User interface

[Architecture overview](README.md)

The window is a React 19 app, written in TypeScript. Vite builds it, and it runs in the system webview. It has no router and no state library. `Root.tsx` shows `App` only after the database of meetings is open. `App.tsx` holds the state that many parts share, through hooks such as `useOpenMeeting` and `useRecordingMeeting`. Each feature under `src/features/` keeps its components, hooks, and tests together. Every call to the Rust core goes through `api` in `src/lib/api/`.

## Layout and components

```mermaid
flowchart LR
    subgraph shell["App.tsx: three columns, two for Settings and setup"]
        direction LR
        subgraph left["Sidebar"]
            list["MeetingList<br/>grouped by day,<br/>multi-select like Finder"]
            search["SearchField<br/>(debounced)"]
            more["LoadMore<br/>(cursor paging)"]
            exportSel["ExportSelectionBar"]
            settingsBtn["Settings button"]
            menu["ContextMenu<br/>Export and Delete,<br/>only Export for a multi-selection"]
        end
        deleteDialog["DeleteMeetingDialog<br/>modal, from the menu<br/>or the meeting's Delete"]
        subgraph main["Workspace: one view at a time"]
            meeting["MeetingView"]
            settings["SettingsView<br/>(sections below)"]
            setup["SetupChecklist"]
        end
        transcript["TranscriptPanel<br/>live while recording,<br/>shown only beside a meeting"]
    end

    subgraph mv["MeetingView"]
        title["TitleField"]
        controls["RecordingControls<br/>(consent reminder)"]
        exportOne["ExportMeetingButton"]
        tabs["Tabs: My notes, Summary, Chat,<br/>and Marks when there are marks<br/>(panels stay mounted)"]
        notepad["Notepad<br/>autosaves after 500 ms"]
        summary["SummaryPanel<br/>Markdown, ModelSetup"]
        chat["ChatPanel<br/>Markdown with citation buttons,<br/>ModelSetup"]
        tabs --> notepad
        tabs --> summary
        marks["MarksPanel<br/>each mark with its lines"]
        tabs --> chat
        tabs --> marks
    end
    meeting --> mv

    chat -- "showSegment: scroll and<br/>highlight a cited line" --> transcript
    marks -- "showSegment" --> transcript
    chat -- "NotepadHandle.select:<br/>select a cited passage" --> notepad
```

`SettingsView` shows these sections, in order:

1. **Startup:** open at login.
2. **Recording:** new meetings, calls, the summary on stop, and the overlay.
3. **Microphone**
4. **Speech detection**
5. **Transcription:** Whistle or Whisper.
6. **Speaker names:** Zoom, Slack, voice groups, and colors.
7. **Vocabulary:** your terms, and the software terms.
8. **Audio recordings:** keep, size, and delete.
9. **Local AI model:** how long it stays loaded, and `ModelSetup`.
10. **Summaries:** your own instructions.
11. **AI apps:** read access and setup.
12. **Encryption:** the recovery key.
13. **Locked meetings**, only when there are any.
14. **Updates**
15. **Export:** every meeting.

A button below the sections shows the setup checklist again.

These rules apply to the window:

- **`VaultGate` comes before `App`.** It shows a screen while the database opens and during the first encryption. It also shows one after an error, and when the meetings are locked. The locked screen asks for the recovery key. When the database is open, `VaultGate` shows the recovery key until you confirm that you saved it. The screens are in `src/features/vault/`.
- **State lives in hooks.** `useMeetingList` loads the list in pages, and searches it. `useSummary` and `useChat` follow their jobs through events. `useAutosave` saves notes in order, and does not lose the last edit. `SummaryDraftsProvider` holds a summary edit that you did not save, above the meeting view.
- **The transcript and the Marks tab share one copy.** `OpenTranscriptProvider` holds the lines and marks of the open meeting. `TranscriptPanel` and `MarksPanel` both read them there.
- **A search match opens the meeting at its place.** `SearchMatches` shows the matches of a meeting. `App` keeps the match that you selected until `MeetingView` or `TranscriptPanel` has loaded and shown it.
- **Model output is Markdown, never HTML.** `features/summary/Markdown.tsx` shows summaries and answers. Its `citation` prop turns groups such as `[S3]` and `[N1]` into buttons.
- **`ModelSetup`** (the download panel) can be in the **Summary** tab and the **Chat** tab at the same time, because the page keeps hidden tabs. `ModelDownloadsProvider` in `App` holds the one state of downloads and imports for every panel. So a running import and its error stay when you leave a panel.

## Talking to the core

The window asks the core to do things through commands. The core tells the window about changes through events.

```mermaid
sequenceDiagram
    participant C as Component or hook
    participant A as src/lib/api/
    participant T as Tauri IPC
    participant R as Rust command

    C->>A: api.summarizeMeeting(id)
    A->>T: invoke("summarize_meeting", { meetingId })
    T->>R: commands::summaries::summarize_meeting
    R-->>T: Ok(()) or CommandError { kind, message }
    T-->>A: resolve or reject
    A-->>C: promise
    Note over C,A: Long work reports back through events
    C->>A: api.onSummaryText(handler)
    A->>T: listen("summary:text")
    R--)T: emit("summary:text", { meetingId, text })
    T--)A: event
    A--)C: handler(payload)
```

`src/lib/api/` declares every command, and these events. `src-tauri/ipc-contract.json` lists the names of all of them.

| Events | Sent by | Used by |
|---|---|---|
| `transcript:segment`, `transcript:removed`, `transcript:preview` | the transcription callbacks in `src-tauri/src/startup/transcription.rs` | `useTranscript`, `TranscriptPanel` (previews), `useSummary` |
| `recording:changed` | `commands::recording` | `useRecordingMeeting` |
| `recording:issue` | `commands::recording`, from the capture threads | `RecordingControls` |
| `recording:muted` | `commands::recording`, when the mute changes, and when a recording stops | `useRecordingMuted`, in the main window and the overlay window |
| `marks:changed` | `commands::marks`, after a mark is saved or removed | `useMarks`, which reads the marks of the meeting again |
| `meeting:open` | the menu bar (`tray.rs`), when you stop a recording there | `useRecordingMeeting`, which shows that meeting |
| `summary:progress`, `summary:text`, `summary:done`, `summary:failed` | the model worker | `useSummary`; on `summary:done`, `App` and `MeetingView` also pick up a new title |
| `chat:progress`, `chat:text`, `chat:done`, `chat:failed` | the model worker | `useChat` |
| `model:download-progress`, `model:download-done`, `model:download-failed` | `models::manager` | `ModelDownloadsProvider` (for `ModelSetup` in the Summary tab, the Chat tab, and Settings) |
| `model:import-progress` | `commands::models`, while an import runs | `ModelDownloadsProvider` |
| `transcription:download-progress`, `transcription:download-done`, `transcription:download-failed` | `models::manager` | `TranscriptionSection` |
| `voice:download-progress`, `voice:download-done`, `voice:download-failed` | `models::manager`, started by `commands::voices` | `VoiceGroupsRow` |
| `voice:groups` | `commands::recording`, after it groups a stopped meeting by voice | `VoiceGroupsNote` |
| `vault:changed` | `startup::meetings`, each time the status of the database changes | `useVaultStatus`, for `VaultGate` |
| `overlay:hover` | `overlay::send_hover`, when the mouse moves on or off the visible part of the overlay, and when the overlay hides under the mouse; sent to the overlay window only | `Overlay`, which shows or hides its buttons |
| `recording:level` | `overlay::level_sink`, 5 times a second for each source, only while the overlay shows; sent to the overlay window only | `Overlay`, in the overlay window |

The window never sends a file path to the core. `import_model`, `export_meeting`, and `export_meetings` open their own dialogs from Rust through the `Picker` trait in `commands/pick.rs`. Each command returns null when you cancel. The window has no dialog permissions.

## Tests, previews, and screenshots

Tests, the preview page, and the screenshots all show the real app with a fake backend in place of the Rust core.

```mermaid
flowchart LR
    fake["src/testing/fakeBackend.ts<br/>in-memory commands and events"]
    tests["App tests and feature tests<br/>(Vitest, Testing Library)"]
    preview["preview.html + src/preview/main.tsx<br/>mockIPC answered by the fake backend"]
    scenes["src/preview/scenes.ts<br/>synthetic scenes"]
    shots["screenshots/scenes.spec.ts<br/>(Playwright: light and dark)"]
    images["docs/screenshots/*.png<br/>committed on purpose"]

    fake --> tests
    fake --> preview
    scenes --> preview
    preview --> shots --> images
```

The real `App` shows in all three. The app bundle holds only `index.html` and `overlay.html`. So the fake backend and the preview never ship.

## Where the code is

| Concern | Code |
|---|---|
| Shell, shared state, view switching | `src/Root.tsx`, `src/App.tsx`, `src/features/meetings/useOpenMeeting.ts`, `src/features/recording/useRecordingMeeting.ts` |
| Opening, encryption, and recovery screens | `src/features/vault/` |
| Commands, events, types | `src/lib/api/` |
| Meeting list, search, selection, meeting view | `src/features/meetings/` |
| Notes, transcript, summary, chat | `src/features/notepad/`, `transcript/`, `summary/`, `chat/` |
| Marked moments | `src/features/marks/` |
| Recording controls and consent | `src/features/recording/` |
| Settings, setup, model download panel, export | `src/features/settings/`, `setup/`, `models/`, `export/` |
| Recording overlay, its own window and entry point | `src/features/overlay/`, `overlay.html` |
| Styling | `src/styles.css` (imports the files in `src/styles/`), `src/styles/theme.css` (custom properties, light and dark) |
