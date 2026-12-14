# Voice groups: decisions the code can't show

- **Status:** Accepted
- **Date:** 2026-12-14

## Context

**Group speakers by voice (Beta)** (#27) puts the lines of each participant in a group, by the sound of the voice. It uses only the **Meeting Participants** audio. It fills the gaps in the names from Zoom and Slack: lines with two voices, short lines, and lines where you talk over someone. The engine is sherpa-onnx with the CAM++ voice model. The tests on #27 chose this engine and its settings.

Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line of code that the note is about. When you change that code, change or remove its note here.

## Decisions

### `src-tauri/src/voices/mod.rs`

- Each transcript line is one turn. Earshot Notes makes one voice embedding for each line. It does not use the pyannote model to find turns. The Rust API of sherpa-onnx can run pyannote only on the whole meeting at once, and that uses memory for the whole meeting. One line is at most 28 seconds, so memory stays small. On a real 50 minute call, the peak was 236 MB. The built-in diarizer used 2.7 GB.
  Code: `let samples = reader.read(line.start_ms - offset_ms, line.end_ms - offset_ms)?;`
- The default threshold comes from one real Zoom call with 4 known speakers. From 0.45 to 0.50, each speaker had a group of its own. At 0.40, two speakers became one group. Above 0.50, one speaker split into many groups. 0.45 is the low end of the good range, so it gives the fewest extra groups.
  Code: `pub const DEFAULT_THRESHOLD: f32 = 0.45;`
- A line starts in the part of the recording that holds its start. When a recording is stopped and started again, the parts can overlap. Then the later part wins, because it holds the newer audio.
  Code: `spans.iter().rposition(|(offset_ms, duration_ms)| {`

### `src-tauri/src/voices/cluster.rs`

- The clustering is average linkage on cosine similarity. It joins two groups when the average similarity of all their pairs of lines is at or above the threshold. It needs only the threshold, not the number of speakers. It is the method that the test on the real call used.
  Code: `pub fn average_linkage(embeddings: &[Vec<f32>], threshold: f32) -> Vec<usize> {`
- The nearest neighbor chain finds the same groups as the plain method, but in about n² steps, not n³. The real 50 minute call had 187 lines of participants, so a 3 hour meeting can have about 700. The plain method would take a long time for that. A test compares the two methods on random data.
  Code: `fn nearest_neighbor_chain(n: usize, similarity: &mut [f32]) -> Vec<Merge> {`
- Groups get numbers in the order that they first speak. So the labels go `Speaker 1`, `Speaker 2`, and so on, from the start of the meeting.
  Code: `fn in_order_of_first_appearance(groups: &mut UnionFind, n: usize) -> Vec<usize> {`

### `scripts/fetch-native.sh`

- Earshot Notes links the static sherpa-onnx library without text to speech. The app does not use text to speech, and that version is smaller. The library adds about 17 MB to the app. It needs no dylib in the bundle and no new entitlement.
  Code: `SHERPA_ARCHIVE="sherpa-onnx-v$SHERPA_VERSION-osx-arm64-static-no-tts-lib"`
- The build script of `sherpa-onnx-sys` downloads the library from GitHub and checks no checksum. So this script downloads it and checks its SHA-256. `SHERPA_ONNX_LIB_DIR` in `src-tauri/.cargo/config.toml` points the crate at it, so the crate never downloads anything. A test fails when this version is not the version of the crate.
  Code: `SHERPA_SHA256="c59422852f4af8d8efbc797785b9e0c0b09c973b2fc01020b375f33b08e71d2c"`
- The test voice model comes from a mirror on Hugging Face, because the other fetches here use Hugging Face. It has the same SHA-256 as the file in the sherpa-onnx release on GitHub.
  Code: `TEST_VOICE_REPO="csukuangfj/speaker-embedding-models"`

### `src-tauri/deny.toml`

- `libbz2-rs-sys` has the short bzip2 license, which is permissive. The build script of sherpa-onnx uses it to unpack files. It is not in the app. So it gets an exception for that one crate, not a place in the list of allowed licenses.
  Code: `crate = "libbz2-rs-sys"`
