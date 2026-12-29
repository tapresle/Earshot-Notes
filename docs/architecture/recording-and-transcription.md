# Recording and transcription

[Architecture overview](README.md)

A recording listens to two sources at the same time. **Me** is your microphone. **Them** is the sound that your Mac plays, which holds the other people on the call. Each source has two threads. One thread takes in the sound. The other cuts the sound into pieces of speech. Both sources send their pieces to one transcription worker. The worker turns each piece into text, saves it, and shows it in the window. While someone still talks, the worker also shows a preview of their words about once a second. So you see the words as people say them (#169).

## Data flow

```mermaid
flowchart LR
    subgraph me["Source: Me"]
        micdev["Microphone<br/>(chosen device or default)"]
        miccap["audio::mic<br/>cpal input stream"]
        micpipe["audio-pipeline-Me"]
    end
    subgraph them["Source: Them"]
        outdev["Default output device"]
        tap["audio::system<br/>Core Audio process tap<br/>(macos-audio crate)"]
        follower["Follower<br/>rebuilds the tap when the<br/>output device changes,<br/>fills the gap with silence"]
        syspipe["audio-pipeline-Them"]
    end

    micdev --> miccap
    outdev --> tap --> follower
    miccap -- "audio::Buffer<br/>(samples + capture rate)<br/>bounded channel, drops when full" --> micpipe
    follower -- "audio::Buffer" --> syspipe

    subgraph pipeline["recording::run_pipeline (per source)"]
        direction TB
        downmix["downmix to mono"]
        resample["audio::resample::To16k<br/>new resampler when the rate changes"]
        chunker["chunker::Chunker<br/>ends a segment after a 2 s pause<br/>(160 ms once past 20 s), at most 28 s;<br/>measures speech time and loudness"]
        downmix --> resample --> chunker
    end
    micpipe -.-> pipeline
    syspipe -.-> pipeline

    kept["recordings::KeptAudio<br/>WAV writer thread<br/>(Keep audio recordings)"]
    resample -- "16 kHz stream" --> kept

    levels["recording::levels::LevelMeter<br/>RMS of each 5th of a second"]
    resample -- "16 kHz stream" --> levels
    overlayWin["Overlay window"]
    levels -. "recording:level<br/>only while the overlay shows" .-> overlayWin

    worker["transcribe::worker::TranscriptionWorker<br/>one thread, one queue"]
    chunker -- "Request::Segment(Job): meeting, source,<br/>start/end ms, 16 kHz clip,<br/>speech stats, keywords, engine" --> worker
    chunker -. "Request::Preview of the open segment<br/>(about once a second, one at a time),<br/>Request::ClearPreview when it closes" .-> worker

    subgraph engines["Engines"]
        whistle["transcribe::whistle<br/>Whistle on the Cactus engine<br/>keyword biasing"]
        whisperEng["transcribe::whisper<br/>Whisper large-v3-turbo<br/>strips [BLANK_AUDIO] labels"]
    end
    worker --> whistle
    worker --> whisperEng

    cleanup["transcribe::cleanup<br/>removes fillers such as 'um',<br/>drops results left empty"]
    whistle --> cleanup
    whisperEng --> cleanup
    phantom["transcribe::phantom<br/>drops 'Thank you.' and similar<br/>from weak clips"]
    cleanup --> phantom

    save["Store::insert_transcribed_segment<br/>vocabulary corrections,<br/>echo removal"]
    phantom --> save
    db[("transcript_segments")]
    save --> db
    ui["Window"]
    save -- "transcript:segment<br/>transcript:removed" --> ui
    embed["voices::live::LineEmbedder<br/>saved Them lines, while<br/>Group speakers by voice is on"]
    save -- "saved Them line<br/>and its clip" --> embed
    vdb[("voice_embeddings")]
    embed --> vdb
    phantom -. "previews: vocabulary only,<br/>never saved" .-> preview["startup/transcription.rs emits<br/>transcript:preview"]
    preview -.-> ui
```

## Starting and stopping a recording

Every start and every stop goes through `commands::recording::start` and `stop`. Never call `recording::start_recording` directly. Those commands update the menu bar and send `recording:changed`. That is how the window finds out about a recording that started from the menu bar.

```mermaid
sequenceDiagram
    autonumber
    participant UI as Window or menu bar
    participant Cmd as commands::recording
    participant Rec as recording::start_recording
    participant Store
    participant Cap as Capture threads
    participant Pipe as Pipeline threads
    participant TW as TranscriptionWorker

    UI->>Cmd: start_recording(meeting)
    Cmd->>Store: read transcription_model
    Cmd->>Rec: start(sources, engine)
    Rec->>Store: offset, keep audio setting, vocabulary keywords
    loop Me, then Them
        Rec->>Store: speech sensitivity for the source
        Rec->>Cap: start capture
        Cap-->>Rec: format (rate, channels) or an error
    end
    Note over Rec: A source that fails is reported,<br/>recording continues with the other.
    Rec->>Store: begin_recording (sets started_at)
    Rec->>TW: preload(engine)
    Rec->>Pipe: spawn one pipeline per source
    Cmd-->>UI: recording:changed, tray icon shows recording

    loop While recording
        Cap->>Pipe: audio::Buffer
        Pipe->>TW: Segment(Job) per finished segment
        TW->>Store: insert_transcribed_segment
        TW-->>UI: transcript:segment / transcript:removed
        Pipe->>TW: Preview of the open segment, then ClearPreview when it closes
        TW-->>UI: transcript:preview (empty text clears it)
    end

    UI->>Cmd: stop_recording
    Cmd->>Rec: stop
    Rec->>Cap: drop captures (streams stop)
    Pipe->>TW: flush the last segment and clear its preview
    Rec->>Store: end_recording (sets ended_at)
    Cmd-->>UI: recording:changed
```

## The transcription worker

The worker turns each piece of speech into text with the engine of the job. If Whisper does not load, the job uses Whistle, so the meeting still gets a transcript.

```mermaid
flowchart TB
    queue["Queue of Jobs<br/>(both sources)"]
    pick{"job.engine"}
    queue --> pick
    pick -- "Whistle" --> w1["Whistle<br/>loaded at app start,<br/>stays loaded"]
    pick -- "Whisper" --> loaded{"Whisper loaded?"}
    loaded -- "yes" --> w2["Whisper<br/>loaded at app start when chosen,<br/>stays loaded (about 1 GB)"]
    loaded -- "load fails" --> w1
    w1 --> result["Transcription<br/>text, language, engine used"]
    w2 --> result
    result --> callback["on_result callback (startup/transcription.rs)<br/>saves and emits"]
```

- **Previews wait for final segments.** A preview runs only when no segment waits in the queue. So a final segment waits for at most one preview. Each source keeps only its latest preview. If its segment closes first, the worker drops the preview, also while the preview runs. Each pipeline sends one preview at a time, one second after the last one. It sends none when the open segment did not grow.
- **Previews get the same cleanup as segments.** The worker removes fillers and invented phrases from a preview, the same as from a segment. `startup/transcription.rs` applies the vocabulary before it sends `transcript:preview` (`{ meetingId, source, startMs, text }`). The app never saves previews, so they never get into an export, a summary, or chat. `TranscriptPanel` shows them after the final segments, outside the live region. A `transcript:preview` with empty text clears them.
- **Whistle lives on one thread.** The Cactus engine holds one model for the whole process, and two threads cannot use it at the same time. So Whistle lives only on this thread. The streaming API of the engine keeps one stream for the whole process, with no handle for each stream. So the app does not use it (#91). In engine 4.2.2, `cactus_stream_transcribe_process` accepts keywords, but it still has no handle for each stream.
- **Both engines get the same clips.** Whistle and Whisper both get clips of 16 kHz audio with one channel, at most 28 seconds long.
- **Settings** > **Transcription** loads Whisper when you choose it. It frees Whisper when you choose Whistle or remove the file.

## Saving a segment

`Store::insert_transcribed_segment` (`store/transcribed.rs`) is the only way to save a segment. It runs in one transaction on the connection of the store. So the vocabulary and the nearby segments that it reads cannot change during the save.

```mermaid
flowchart TB
    input["New segment from the worker<br/>(source, times, text heard)"]
    source{"Source"}
    input --> source

    subgraph mepath["Me"]
        theirs["Read Them lines within 2 s<br/>of this segment"]
        isEcho{"transcribe::echo::is_echo<br/>on the vocabulary-corrected text:<br/>3+ words, 70% found in order<br/>in Them's lines?"}
        strip["echo::without_echo<br/>drop runs of 4+ words<br/>repeated from Them"]
        empty{"Anything left?"}
        correctMe["vocabulary: replace mishearings;<br/>keep the original in heard_text"]
        theirs --> isEcho
        isEcho -- "no" --> strip --> correctMe --> empty
    end

    subgraph thempath["Them"]
        correctThem["vocabulary: replace mishearings;<br/>keep the original in heard_text"]
        insertThem["Insert the segment"]
        earlier["remove_echoes_of: earlier Me<br/>segments within 2 s that echo it<br/>are deleted or stripped,<br/>except lines you edited"]
        correctThem --> insertThem --> earlier
    end

    source -- "Me" --> theirs
    source -- "Them" --> correctThem
    drop["Not saved"]
    isEcho -- "yes" --> drop
    empty -- "no" --> drop
    insertMe["Insert the segment"]
    empty -- "yes" --> insertMe

    events["startup/transcription.rs emits transcript:segment<br/>for new and updated segments,<br/>transcript:removed for deleted ones"]
    insertMe --> events
    earlier --> events
```

Without headphones, the microphone hears the words of the other people again, and they come back as **Me**. Echo removal compares text, not audio. The two sources close their segments on their own pauses, and either one can come first.

## Grouping by voice

**Group speakers by voice** gives the **Them** lines of a meeting a speaker name from the sound of each voice (#27). It can be on only while **Name speakers in Zoom calls** or **Name speakers in Slack huddles** is on.

```mermaid
flowchart TB
    line["Saved Them line<br/>and the 16 kHz clip the worker holds"]
    embed["voices::live::LineEmbedder<br/>CAM++ on sherpa-onnx, loaded on first use"]
    vdb[("voice_embeddings<br/>one row per line, kept for about one day")]
    line --> embed --> vdb
    stop["commands::recording stop"]
    job["voices::job::group_before_summary"]
    stop --> job
    names{"A Them line has a name<br/>from Zoom, Slack, or you?"}
    job --> names
    names -- "no" --> summary
    cluster["voices::cluster::average_linkage<br/>every line of the meeting,<br/>threshold 0.48"]
    names -- "yes" --> cluster
    labels["voices::labels<br/>majority Zoom or Slack name,<br/>else Speaker 1, Speaker 2"]
    cluster --> labels
    apply["Store::apply_voice_labels<br/>only lines with voice_group set<br/>or with no name"]
    labels --> apply
    apply -- "voice:groups" --> ui["Window"]
    apply --> summary["Queue the summary,<br/>if summarize on stop is on"]
```

- **No audio on disk.** The embedder uses the clip that the worker already holds for the line. A line gets no voiceprint when its clip is too short for the voice model.
- **A break doesn't split the groups.** The job clusters every stored voiceprint of the meeting, so a meeting that you stop and resume gets one set of groups. The app deletes voiceprints about one day after the meeting starts. If you continue the meeting later, the job groups only the new lines, and a new voice never gets a number that an old line has.
- **Names from people win.** A name from Zoom or Slack never changes. `voices::rename` renames a speaker in one meeting and clears `voice_group`, so the job treats your name the same as a name from Zoom or Slack. A rename to a name that is already in the meeting merges the two.
- **A failure still summarizes.** The job stores a failure, such as a missing voice model, in `meetings.voice_groups_error`, sends `voice:groups`, and queues the summary anyway.

## Where the code is

| Concern | Code |
|---|---|
| Start, stop, and the pipeline loop | `src-tauri/src/recording.rs`, `src-tauri/src/recording/` |
| Microphone capture and device list | `src-tauri/src/audio/mic.rs` |
| System audio tap and output-device following | `src-tauri/src/audio/system.rs`, `src-tauri/crates/macos-audio` |
| Resampling to 16 kHz | `src-tauri/src/audio/resample.rs` |
| Speech segmentation and sensitivity | `src-tauri/src/chunker.rs` |
| Kept audio | `src-tauri/src/recordings.rs` |
| Worker, engines, filler cleanup, phantom filter, echo | `src-tauri/src/transcribe/` |
| Vocabulary terms and corrections | `src-tauri/src/vocabulary.rs`, `src-tauri/src/store/transcribed.rs` |
| Marked moments, and the audio clock that times them | `src-tauri/src/commands/marks.rs`, `src-tauri/src/marks.rs`, `src-tauri/src/recording/clock.rs` |
| Level meter for the recording overlay | `src-tauri/src/recording/levels.rs`, `src-tauri/src/overlay.rs` |
| Voiceprints, grouping, labels, and renames | `src-tauri/src/voices/`, `src-tauri/src/store/voices.rs` |
