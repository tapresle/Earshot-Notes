# Recording pipeline: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/chunker.rs`

- `File overview`: Splits a 16 kHz mono stream into speech segments that fit Whistle's 30 s limit. An energy-based voice activity detector marks 20 ms frames as speech or silence. A segment starts at the first speech frame (with a short pre-roll so the first syllable isn't clipped) and ends after a pause, earlier on a shorter pause once the segment is long, or at the hard length cap. The pause that ends a segment is long (2 s), because people pause mid-sentence and Whistle transcribes a whole sentence far better than its pieces: a word like "async" needs the words around it. A closed segment keeps only `TRAILING_SILENCE_FRAMES` of the pause, so clips don't end in long silence.
- `pub const MIC_MIN_SPEECH_RMS: f32 = 0.01;`: Absolute floor for the microphone, so a near-silent room or the microphone's own hiss isn't treated as speech.
- `pub const SYSTEM_MIN_SPEECH_RMS: f32 = 0.003;`: Absolute floor for system audio (about -50 dBFS). Call audio is quieter than a close microphone and arrives noise-suppressed, so the microphone floor drops quiet speakers. Silence there is digital silence, so a lower floor is safe.
- `const NOISE_MULTIPLIER: f32 = 3.0;`: Speech must be this many times louder than the tracked background noise.
- `pub enum Sensitivity`: How readily quiet audio counts as speech. Each level sets the absolute floor; `Normal` uses `MIC_MIN_SPEECH_RMS` and `SYSTEM_MIN_SPEECH_RMS`.
- `pub struct Speech`: How much speech a segment holds. A segment can be mostly pre-roll and trailing silence, which Whistle may still turn into words.
- `pub margin: f32,`: How many times louder than the speech threshold the speech frames were, on average. Always above 1.
- `let rate = match (speech, rms < floor)`: Follow the background down quickly and up slowly. During speech the floor still creeps up, so noise that starts mid-stream (a fan, an air conditioner) is absorbed in about 15 s. Pauses between words pull it back down, so real speech isn't affected.
- `let audio = concat(&[`: People pause this long mid-sentence; splitting there costs Whistle the context.
- `let audio = concat(&[tone(1000), silence(1000)]);`: The noise floor is seeded from the first frame, so speech that starts at the very first frame is detected only once pauses pull the floor down. Here detection begins at the third syllable (500 ms).

### `src-tauri/src/recording.rs`

- `const CAPTURE_BACKLOG: usize = 256;`: Interleaved buffers the pipeline may fall behind by before capture drops audio (about 2.5 s at typical 10 ms device buffers).
- `pub fn start_recording(`: Starts every source it can and records the meeting if at least one works. `transcription` is the worker and the engine for this recording's segments, or why transcription is unavailable. The meeting is marked as recording only after a capture is running, so a failed start leaves it unchanged.
- `let keywords = store`: The vocabulary forbids control characters, so the terms never contain a NUL.
- `pub fn stop_recording(store: &Store, recorder: &Recorder) -> Result<Option<i64>, Record...`: Stops the active recording, waits for its last segments to be queued for transcription, and returns the meeting it belonged to.
- `pub fn stop_recording_of(`: Stops the active recording only if it belongs to `meeting_id`, so a stop meant for one recording never ends another that started since. Returns the meeting it stopped, if any.
- `pub fn with_keywords(mut self, keywords: Option<Arc<CString>>) -> Self`: Biases this pipeline's transcription toward `keywords`.
- `pub fn run_pipeline(`: Converts captured buffers into transcription jobs until the capture closes, handing the 16 kHz audio to `kept` first when the recording keeps its audio. While a segment is open, it also asks for a preview of it about once a second, one at a time, and clears the preview once the segment closes. `resampler` starts at the capture's initial rate. When a buffer arrives at another rate, the pipeline replaces it, first flushing the old one so later segments keep their timing.
- `fn due(&mut self, start: u64, len: usize) -> Option<Arc<AtomicBool>>`: Whether to send a preview of the open segment starting at `start`, now `len` samples long: a second after the last one, once the worker has finished it, and only if it heard more (a pause adds nothing, as it's trimmed). Returns the flag to send with it.
- `const KEPT_TOLERANCE: usize = 40 * 16;`: The resampler holds back about 20 ms that only a rate change flushes, so a kept file can be that much shorter than the audio sent.

### `src-tauri/src/recordings.rs`

- `const BACKLOG: usize = 1024;`: Buffers the writer may fall behind by before audio is dropped from the file (about 10 s at typical 10 ms device buffers).
- `const FLUSH_EVERY: u64 = 2 * SAMPLE_RATE as u64;`: Samples written between header updates, so a crash loses at most this much.
- `let file = File::options().write(true).create_new(true).open(&path)?;`: `create_new` refuses to replace an earlier recording's file.
- `pub struct KeptAudio`: One source's kept audio. The pipeline pushes samples without waiting, and `finish` completes the file once the recording ends.
- `pub fn push(&mut self, samples: &[f32])`: Hands samples to the writer. Never blocks: when the writer is behind, the samples are dropped and later replaced with silence.
- `if let Some(chunks) = self.chunks.take()`: Blocking is fine now that the recording is over: hand over any silence still owed.
