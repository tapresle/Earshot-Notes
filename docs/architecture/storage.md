# Storage

[Architecture overview](README.md)

Everything that Earshot Notes keeps is in the app data folder (`~/Library/Application Support/com.tedpresley.earshot/`). The folder holds one encrypted SQLite database, the models that you downloaded or imported, and the kept audio when that setting is on. Logs go to `~/Library/Logs/com.tedpresley.earshot/`.

## Files on disk

```mermaid
flowchart LR
    subgraph data["App data folder"]
        db[("earshot.db<br/>SQLite with SQLCipher,<br/>WAL journal, foreign keys on")]
        lockedDb["earshot-locked-DATE/<br/>a database without a key, and its recordings/<br/>(after Continue without my meetings)"]
        subgraph models["models/"]
            gguf["*.gguf<br/>summary and chat models<br/>(downloaded or imported)"]
            whisperBin["ggml-large-v3-turbo-q5_0.bin<br/>Whisper, when downloaded"]
            voiceModel["3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx<br/>the voice model, when downloaded"]
            part["*.part<br/>an unfinished download,<br/>resumed next time"]
        end
        subgraph rec["recordings/MEETING_ID/"]
            wav["OFFSET-SOURCE.wav<br/>16 kHz mono, per source<br/>(Keep audio recordings)"]
        end
    end
    subgraph bundle["App bundle"]
        whistle["Resources/models/whistle.cact"]
        licenses["Resources/licenses/"]
        dylib["Frameworks/libearshot_whisper.dylib"]
    end
    logs["~/Library/Logs/.../Earshot Notes.log<br/>at most 1 MB, one file"]
```

## Encryption

SQLCipher encrypts the whole database file with a random 256-bit key, and also its `-wal` file. `vault::open::open` runs on its own thread at start, and every other part of the app waits for it.

```mermaid
flowchart TD
    start["App start"] --> moves["Finish a move that a quit interrupted"]
    moves --> file{"What is earshot.db?"}
    file -- "missing" --> create["Save a new key, read it back,<br/>and create an encrypted database"]
    file -- "not encrypted" --> convert["Save a new key, make an encrypted copy,<br/>compare it, replace the original"]
    file -- "encrypted" --> key{"Does the saved key open it?"}
    key -- "yes" --> ready["Ready: the window shows your meetings"]
    key -- "no key, or the wrong key" --> locked["Recovery screen"]
    key -- "the keychain has an error" --> failed["Only Try again"]
    create --> ready
    convert --> ready
    locked -- "recovery key" --> ready
    locked -- "Continue without my meetings" --> aside["Move the database and recordings/<br/>to earshot-locked-DATE/"]
    aside --> create
```

- **Where the key is.** `vault::keychain` keeps it in the protected keychain, in the access group from the app's own signature. A build without that entitlement uses the folder `com.tedpresley.earshot.dev`, and `vault::keeper::KeyFile` keeps the key in the file `database.key` there.
- **The recovery key** is the same key as 56 letters and numbers. The last few are a check, so a typing mistake shows at once (`vault::key`).
- **The first start after an update** encrypts the old database (`vault::convert`). It compares every row of every table, the schema, and the version (`vault::compare`) before it replaces the original. When anything fails, the original stays, and the next start tries again.
- **Before the database is open,** `may_run` in `lib.rs` refuses each command except the four that open it. `Status` in `vault::state` reaches the window through `vault_status` and the event `vault:changed`.
- **Locked meetings** in **Settings** restores or deletes a folder that **Continue without my meetings** made (`vault::locked`). `store::merge` copies the old meetings in one transaction, with new IDs. Then the kept audio moves to the new IDs. The setting `unfinished_restores` holds the restores whose audio still has to move, and the next start finishes them.
- **What encryption doesn't cover:** kept audio recordings, exports, copied text, and old backups.

## Access for AI apps

An AI app that you connect starts the program of Earshot Notes a second time, as `earshot mcp`. This process is an MCP server. It reads the same database as the app, but it can never write to it. **Let AI apps read your meetings** is off by default.

```mermaid
flowchart LR
    aiapp["AI app"] -- "tool call, on standard input" --> server["earshot mcp<br/>(src-tauri/src/mcp/)"]
    server --> open["Read the key,<br/>open the database read-only"]
    open --> on{"Is access on, in the<br/>database and the keychain?"}
    on -- "no" --> refuse["Refuse, and say how<br/>to turn it on"]
    on -- "yes" --> read["search_meetings<br/>get_meeting<br/>get_transcript"]
    read -- "JSON, on standard output" --> aiapp
```

The server does these steps for each call, and then closes the database. So it works while the app is open, closed, or recording, and a change of the switch works at once. [Access for AI apps](../decisions/features/ai-app-access.md) explains the choices.

## Database schema

A migration is a numbered SQL file in `src-tauri/migrations/`. `store::migrations` applies them in order, and uses `PRAGMA user_version` to know which ones already ran.

```mermaid
erDiagram
    meetings ||--o| notes : "has"
    meetings ||--o{ transcript_segments : "has"
    meetings ||--o{ summaries : "has"
    meetings ||--o{ chat_messages : "has"
    meetings ||--o{ marks : "has"
    transcript_segments ||--o| voice_embeddings : "has"
    models ||..o{ summaries : "model_id (kept after removal)"
    models ||..o{ chat_messages : "model_id"

    meetings {
        INTEGER id PK
        TEXT title
        INTEGER created_at "Unix ms"
        INTEGER started_at "first recording start"
        INTEGER ended_at "recording stop"
        TEXT voice_groups_error "last grouping failure"
    }
    notes {
        INTEGER meeting_id PK,FK
        TEXT body_markdown
        INTEGER updated_at
    }
    transcript_segments {
        INTEGER id PK
        INTEGER meeting_id FK
        TEXT source "me or them"
        INTEGER start_ms "offset from started_at"
        INTEGER end_ms
        TEXT text "vocabulary-corrected, or your edit"
        TEXT language
        TEXT heard_text "original, when corrected or edited"
        TEXT speaker "name from Zoom, Slack, a group, or you"
        INTEGER voice_group "set when the voice job labeled it"
        INTEGER edited "1 after you edit the line"
    }
    summaries {
        INTEGER id PK
        INTEGER meeting_id FK
        INTEGER upto_ms "transcript covered"
        INTEGER is_final "0 while recording"
        TEXT body_markdown
        TEXT model_id
        INTEGER created_at
        INTEGER edited "1 for your text"
    }
    chat_messages {
        INTEGER id PK
        INTEGER meeting_id FK
        TEXT role "user or assistant"
        TEXT body_markdown
        TEXT sources_json "store::Citation array"
        TEXT model_id "NULL for questions"
        INTEGER created_at
    }
    marks {
        INTEGER id PK
        INTEGER meeting_id FK
        INTEGER at_ms "time of the click in the meeting"
    }
    voice_embeddings {
        INTEGER segment_id PK,FK
        BLOB embedding "a voiceprint"
    }
    models {
        TEXT id PK
        TEXT display_name
        TEXT file_path
        INTEGER size_bytes
        TEXT sha256 UK
        TEXT source "import or download"
        TEXT source_url
        TEXT version
        TEXT min_runtime
        INTEGER added_at
    }
    settings {
        TEXT key PK
        TEXT value
    }
    meeting_ids {
        INTEGER last_id "last meeting ID used"
    }
```

- When you delete a meeting, the database also deletes every row that belongs to it. The app also deletes the folder of its kept audio. While the meeting records, the app refuses to delete it. If a summary or a chat answer of the meeting runs, the app cancels it.
- A new meeting never gets the ID of a deleted meeting. `meeting_ids` has one row, which holds the last ID that a meeting got. `Store::create_meeting` adds one to it in the same transaction that saves the meeting. There is one exception. If you deleted the newest meeting before the update that added `meeting_ids`, the next meeting can get that ID one time.
- No table points to `models`. So summaries and answers keep the ID of the model after you remove the model.
- Whisper has no row in `models`. It counts as installed when its file is in `models/`.
- Voiceprints in `voice_embeddings` stay for about one day. At app start, after each stop, and every hour while the app is open (`voices::cleanup`), `voices::job::delete_expired` deletes the voiceprints of meetings that started more than a day before. While the app is closed, nothing deletes them until the next start. Turning off **Group speakers by voice** deletes all of them. The app can't change a locked database, so the locked copy keeps its encrypted voiceprints until you restore or delete it.
- `marks` holds only the time of each click. `marks::Mark` works out the lines that a mark covers: the 30 seconds before the click, and the line that someone says at the click.
- A crash or a forced quit can leave a meeting marked as recording. At start, `close_interrupted_recordings` sets `ended_at` on each of these meetings to the end of its last transcript line or its last mark, whichever is later. With no lines and no marks, that is the start time.

## Settings

Settings are rows of a key and a value in `settings`. The app reads and writes them through `Store::setting` and `Store::set_setting`.

| Key | Holds | Read when |
|---|---|---|
| `selected_model_id` | the summary and chat model | each summary or question |
| `keep_model_loaded` | `KeepLoaded`: never, 5 or 15 minutes, always | worker start, and when changed |
| `transcription_model` | `whistle` or the Whisper ID | app start, recording start, and when changed |
| `input_device_id` | the chosen microphone | recording start |
| `mic_speech_sensitivity`, `system_speech_sensitivity` | `chunker::Sensitivity` per source | recording start |
| `vocabulary` | terms and mishearings, as JSON | recording start, each saved segment, prompts |
| `summary_instructions` | your own summary instructions; absent means the default | each summary, when requested |
| `keep_audio_recordings` | `on` to keep WAV files | recording start |
| `recovery_key_saved` | `on` after you press **OK** in the recovery key message | when the window opens the meetings |
| `let_ai_apps_read` | `on` to let AI apps read your meetings; the keychain must allow it too | each request of an AI app, and when the window shows the setting |
| `unfinished_restores` | restored folders whose audio still has to move, as JSON; absent when there are none | app start, and each restore |
| `setup_complete` | whether the setup checklist finished | when the window loads |
| `record_new_meetings` | `on` to start a recording when you create a meeting | each new meeting |
| `summarize_on_stop` | `on` to summarize a meeting when you stop its recording | each stop |
| `record_calls` | `on` to watch for calls | app start, each call, and when changed |
| `call_start` | `ask` or `record`: what happens when a call starts; absent means `ask` | each call start |
| `stop_when_call_ends` | `off` to keep the recording after a call ends; absent means on | each call end |
| `name_zoom_speakers`, `name_slack_speakers` | `on` to read the names of speakers from the call window | each check of the call windows while a recording runs |
| `color_speakers` | `on` to give each speaker in the transcript a color | when the transcript loads, and when changed |
| `group_speakers` | `on` to group participant lines by voice; it can be on only while a `name_*_speakers` switch is on | each saved participant line, and each stop |
| `show_recording_overlay` | `off` to hide the recording overlay; absent means on | each start and stop of a recording, and when changed |
| `recording_overlay_position` | where you dragged the overlay, as `x,y` in points | each time the overlay shows |

Most switches are off until you turn them on. The app stores `on` for them, and removes the row when you turn them off. `stop_when_call_ends` and `show_recording_overlay` are the opposite. They are on until you turn them off, so the app stores only `off`.

The app does not store **Open at login** here. That is the login item setting of macOS, and the app reads it each time.

## Search

Search uses four FTS5 indexes: one for titles, one for notes, one for the transcript, and one for summaries.

```mermaid
flowchart LR
    meetings["meetings.title"] -- "triggers" --> mfts["meetings_fts"]
    notes["notes.body_markdown"] -- "triggers" --> nfts["notes_fts"]
    segs["transcript_segments.text"] -- "triggers" --> tfts["transcript_fts"]
    sums["summaries.body_markdown"] -- "triggers" --> sfts["summaries_fts"]
    query["list_meetings(query, cursor)"] --> terms["store::search: each word<br/>quoted as a prefix"]
    terms --> mfts
    terms --> nfts
    terms --> tfts
    terms --> sfts
    mfts --> union["meetings matching every word,<br/>in any of the four"]
    nfts --> union
    tfts --> union
    sfts -- "newest summary only" --> union
    union --> page["one page, newest first,<br/>keyed on (created_at, id)"]
    page --> best["store::search::matches:<br/>best match and count<br/>for each meeting on the page"]
```

- The four FTS5 tables are indexes over the content of other tables (external content). They use the `unicode61 remove_diacritics 2` tokenizer. So search ignores capital letters and accents.
- Triggers keep the indexes the same as their tables after each insert, update, and delete. A migration that builds one of those tables again must also make its index and triggers again.
- Each page of the list starts from the last meeting of the page before, found by `(created_at, id)` with the `meetings_page` index. It does not skip a count of rows.
- For each meeting on the page, search finds the lines that match in the notes, the newest summary, and the transcript. FTS5 marks the matched words. The line with the most search words is the best match. For a tie, the order is notes, summary, then transcript. The page has only the best match and the number of matches. `meeting_matches` gives the others, up to 50.

## Concurrency

`Store` holds one `rusqlite::Connection` behind a `Mutex`. Every caller takes the lock for its query or transaction: a command on the group of threads for slow work, the transcription worker, or the model worker. Some writes must agree with what they read, such as the save of a transcribed segment, or a new pass of the vocabulary. Each of these runs in one transaction under that lock.

## Where the code is

| Concern | Code |
|---|---|
| Connection, migrations | `src-tauri/src/store/mod.rs`, `src-tauri/src/store/encrypted.rs`, `src-tauri/src/store/migrations.rs` |
| The key, the first encryption, the recovery screen, locked meetings | `src-tauri/src/vault/`, `src-tauri/src/startup/meetings.rs`, `src/features/vault/` |
| Restoring locked meetings | `src-tauri/src/vault/locked.rs`, `src-tauri/src/store/merge.rs` |
| Meetings, notes, paging | `src-tauri/src/store/meetings.rs` |
| Segments, recording start and end | `src-tauri/src/store/transcript.rs`, `src-tauri/src/store/transcribed.rs` |
| Search | `src-tauri/src/store/search.rs`, `src-tauri/src/store/search/` |
| Marked moments | `src-tauri/src/store/marks.rs`, `src-tauri/src/marks.rs` |
| Edits to transcript lines | `src-tauri/src/store/corrections.rs` |
| Summaries, chat, models, settings, vocabulary | `src-tauri/src/store/summaries.rs`, `chat.rs`, `models.rs`, `settings.rs`, `vocabulary.rs` |
| Export queries | `src-tauri/src/store/export.rs` |
| Kept audio files | `src-tauri/src/recordings.rs` |
