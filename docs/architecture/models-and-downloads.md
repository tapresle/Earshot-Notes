# Models and downloads

[Architecture overview](README.md)

Earshot Notes uses three kinds of model files.

- Summary and chat models are GGUF files that llama.cpp runs.
- Transcription uses Whistle, which comes with the app, or Whisper large-v3-turbo, which you can download.
- **Group speakers by voice** uses a voice model, CAM++, which sherpa-onnx runs. You download it from **Settings** the first time that you turn the setting on.

The code of the app pins every file that you can download: the Hugging Face commit, the size, and the SHA-256 checksum.

## The pinned registry

The list of known models is part of the app's code. The app builds the download link of each model from this list.

```mermaid
flowchart TB
    subgraph registry["models::mod.rs (compiled into the app)"]
        known["KNOWN_MODELS: KnownModel entries<br/>id, file name, quantization,<br/>repo, revision, sha256, size,<br/>min_runtime, description, context_limit"]
        order["display_order: the recommended model first,<br/>then by size"]
        turbo["WHISPER_TURBO<br/>pinned the same way,<br/>kept out of KNOWN_MODELS"]
        voice["VOICE_CAMPPLUS<br/>pinned the same way,<br/>kept out of KNOWN_MODELS"]
        limit["resolve_context_limit(path, sha256)<br/>registry limit for known models;<br/>header-measured budget cap otherwise"]
    end
    url["KnownModel::url()<br/>huggingface.co/{repo}/resolve/{revision}/{file}"]
    known --> url
    turbo --> url
    voice --> url
    known --> order
    known --> limit
```

The window only sends the ID of a model. The Rust core finds the ID in the list and makes the link. So the window cannot make the app download from any other place.

## Downloading

The app downloads to a `.part` file first. It checks the size and the checksum. Only then does it give the file its final name.

```mermaid
sequenceDiagram
    autonumber
    participant UI as Window
    participant Cmd as download_model or<br/>download_transcription_model
    participant DL as models::manager::Downloads
    participant T as model-download thread
    participant HF as Hugging Face
    participant Disk as models/
    participant Store

    UI->>Cmd: model ID
    Cmd->>Cmd: look up the pinned entry (unknown ID: refused)
    Cmd->>DL: start(job, event sink)
    DL-->>Cmd: Busy if any download is running
    DL->>T: spawn
    T->>Disk: size of the .part file, if any
    T->>HF: GET the pinned URL, with Range from that offset
    loop Body read on its own thread
        HF-->>T: bytes
        T->>Disk: append to .part
        T-->>UI: download-progress (every 250 ms)
        Note over T: Checks cancel every 200 ms,<br/>fails after 60 s with no data
    end
    T-->>UI: download-progress (Verifying)
    T->>Disk: check size and SHA-256
    alt matches
        T->>Disk: rename .part to the final name<br/>(with a number if another model has that name)
        T->>Store: add or update the model row (summary models only)
        T-->>UI: download-done
    else doesn't match
        T->>Disk: delete .part
        T-->>UI: download-failed (corrupt)
    end
```

- Summary models send events named `model:download-*`. Whisper sends events named `transcription:download-*`. The voice model sends events named `voice:download-*`. `Downloads` runs only one download at a time, for all three kinds.
- If you cancel, or the connection fails, the app keeps the `.part` file. The next try continues from it.
- If a summary model with the same SHA-256 is already installed, the app does not download it again.
- The app gives a file its final name only after the check passes. That is why a Whisper file in `models/` counts as installed, with no row in the database.

## Finding model files again

A new database has no records of models, but the models folder can still have their files. At each start, after the database opens, `vault::found_models::list_found` looks for them on its own thread.

- It checks a file only when the name and the size match a known model, and no installed model has that ID, checksum, or file name.
- It compares the SHA-256 checksum of the file with the pinned one. If they match, the model is installed again, with no download.
- If they don't match, the app doesn't list the file, and you can download the model. The file stays until the download replaces it.
- The check runs in `Downloads`, like a download. The window gets the same events and shows **Verifying the download…**.

## Importing a GGUF file

You can also add a GGUF file that you already have. The app checks that it is a GGUF file, copies it into the models folder, and records it.

```mermaid
flowchart TB
    cmd["import_model()"]
    pick["You choose a file<br/>(the dialog plugin, opened by Rust)"]
    header{"Starts with the GGUF magic?"}
    usable{"Fits the memory budget,<br/>readable header,<br/>long enough context?"}
    maybeKnown{"Same size as<br/>a known model?"}
    hash["SHA-256 of the file"]
    already{"Already installed?"}
    knownq{"Matches a registry entry?"}
    asKnown["Use the entry's id, name, version,<br/>file name, and context limit"]
    asLocal["id local- and a hash prefix,<br/>name from the file name,<br/>context measured from<br/>the file at load, 32K at most"]
    copy["Copy into models/<br/>(unique name, or in place of<br/>the old file of the same model)"]
    row["Add or update the models row;<br/>selected only if it's the first model"]
    cmd --> pick --> header
    pick -- "cancel" --> none["Returns null"]
    hash -- "cancel" --> none
    copy -- "cancel" --> none
    header -- "no" --> notModel["ImportError::NotAModel"]
    header -- "yes" --> usable
    usable -- "yes" --> hash
    usable -- "no" --> maybeKnown
    maybeKnown -- "no" --> unusable["ImportError::Unusable"]
    maybeKnown -- "yes" --> hash
    hash -- "unusable, and not<br/>a known model" --> unusable
    hash --> already
    already -- "yes" --> existing["Return the existing row"]
    already -- "no" --> knownq
    knownq -- "yes" --> asKnown --> copy
    knownq -- "no" --> asLocal --> copy
    copy --> row
```

The import refuses a model that the app can't use, before it reads the whole file. The one exception is a file with the exact size of a known model: only its checksum can show if it is that model. The check needs only the size of the file and its header. A summary or a chat runs the same check when it loads a model that is not in the list, so the two can't disagree.

Only one import copies a file at a time. If you import the same file twice, the second import waits and then returns the existing row. If the models folder already has the file of a known model under its normal name, with no row, the import adds the row and copies nothing.

The import sends `model:import-progress` events with its ID, its step (`waiting`, `checking`, or `copying`), and the bytes done. `cancel_import` stops the import with that ID, in any step. It leaves no unfinished copy and no row, and `import_model` returns null. A copy on the same disk is one copy, which macOS can usually make almost at once, so it shows no progress. A copy from another disk goes in parts.

The import copies to a file that ends in `.copying`, and then renames it. If you quit during the copy, that file stays. The next start of the app deletes it, right after the database opens. No import can run yet at that time.

## Choosing and removing models

```mermaid
flowchart LR
    subgraph summaryModel["Summary and chat model"]
        sel["select_model"] --> unload1["save selected_model_id,<br/>then queue ModelWorker::unload<br/>(after any running job)"]
        rm["remove_model"] --> idle["ModelWorker::when_idle:<br/>unload, delete the file<br/>(only inside models/),<br/>forget the row"]
    end
    subgraph transcriptionModel["Transcription model"]
        selT["select_transcription_model"] --> saveT["save transcription_model<br/>(Whisper only if installed)"] --> pre["TranscriptionWorker::preload:<br/>load Whisper, or free it<br/>when Whistle is chosen"]
        rmT["remove_transcription_model"] --> preW["preload(Whistle) queues<br/>freeing Whisper"] --> delT["remove_whisper: delete the file,<br/>fall back to Whistle"]
    end
```

The next recording reads `transcription_model` when it starts. A recording that already runs keeps the engine that it started with.

A removal takes turns with a download or an import that saves its file. So a removal can't leave the file of a download or an import without its row.

## Where the code is

| Concern | Code |
|---|---|
| Registry, display order, removal | `src-tauri/src/models/mod.rs` |
| Import | `src-tauri/src/models/import.rs` |
| Progress and cancel of an import | `src-tauri/src/models/import/watch.rs`, `src-tauri/src/models/imports.rs` |
| Whether the app can use an unlisted model | `src-tauri/src/models/usable.rs`, `src-tauri/src/models/gguf.rs`, `src-tauri/src/models/gguf/` |
| Where the file of a model goes | `src-tauri/src/models/file_place.rs` |
| Deleting unfinished copies | `src-tauri/src/models/unfinished_copies.rs` |
| Download, resume, verify | `src-tauri/src/models/download.rs` |
| One download at a time, events | `src-tauri/src/models/manager.rs`, `src-tauri/src/commands/models.rs` |
| Finding model files again | `src-tauri/src/vault/found_models.rs`, `src-tauri/src/models/found_file.rs`, `src-tauri/src/startup/found_models.rs` |
| Whistle and Whisper selection | `src-tauri/src/models/transcription.rs`, `src-tauri/src/commands/transcription.rs` |
| Voice model path and download | `src-tauri/src/models/voices.rs`, `src-tauri/src/commands/voices.rs` |
| Download panel and model lists | `src/features/models/`, `src/features/settings/` |
| Checking for newer pins upstream | `scripts/upstream/check.ts`, `scripts/upstream/pins.ts` |
| Finding new candidate models | `scripts/upstream/models.ts`, `scripts/upstream/filters.ts`, `scripts/upstream/gguf.ts` |
