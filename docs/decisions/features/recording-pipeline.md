# Recording pipeline

## Notes

### `src-tauri/src/chunker.rs`

- This cuts a stream of 16 kHz audio with one channel into pieces of speech, called segments. Whistle can take at most 30 seconds at a time, so each segment fits in that limit.
  - A simple detector looks at the loudness of each 20 ms frame, and marks it as speech or silence.
  - A segment starts at the first frame of speech. It also keeps a short time before that frame, so the recording keeps the first syllable.
  - A segment ends after a pause. Once the segment is long, a shorter pause ends it. A segment also ends at the length limit.
  - The pause that ends a segment is long, 2 seconds. People pause in the middle of a sentence. Whistle writes a whole sentence much better than its parts, because a word like "async" needs the words around it.
  - A closed segment keeps only 500 ms of the pause (`TRAILING_SILENCE_FRAMES`). So clips do not end in long silence.

  Code: the whole file
- This is the lowest loudness that counts as speech from the microphone. So a room that is almost silent, or the hiss of the microphone itself, is not speech.
  Code: `pub const MIC_MIN_SPEECH_RMS: f32 = 0.01;`
- Sound from a call is quieter than your voice in the microphone. Call apps also remove background noise before the sound gets to your Mac. So Earshot Notes counts quieter sound as speech for **Them** than for **Me**. The limit for **Them** is about -50 dBFS. With the limit for the microphone, it would miss quiet people on the call. When nobody on the call talks, the sound is fully silent. So the lower limit does not pick up noise.
  Code: `pub const SYSTEM_MIN_SPEECH_RMS: f32 = 0.003;`
- Speech must be 3 times louder than the background noise that the detector tracks.
  Code: `const NOISE_MULTIPLIER: f32 = 3.0;`
- This sets how easily quiet sound counts as speech. Each level sets the lowest loudness for speech. `Normal` uses `MIC_MIN_SPEECH_RMS` and `SYSTEM_MIN_SPEECH_RMS`.
  Code: `pub enum Sensitivity`
- This tells how much speech a segment holds. A segment can be mostly the time before the speech and the silence after it. Whistle can still turn that into words.
  Code: `pub struct Speech`
- This tells how many times louder than the speech limit the speech frames were, on average. It is always more than 1.
  Code: `pub margin: f32,`
- The detector follows the background noise down fast, and up slowly. During speech, the level still goes up a little. So noise that starts in the middle, such as a fan or an air conditioner, becomes part of the background in about 15 seconds. The pauses between words pull the level back down. So real speech is not affected.
  Code: `let rate = match (speech, rms < floor)`

### `src-tauri/src/chunker/tests.rs`

- In a test: people pause this long in the middle of a sentence. A cut there takes away the context that Whistle needs.
  Code: `let audio = concat(&[`
- In a test: the detector learns the background noise from the first frame. So when speech starts at the very first frame, the detector finds it only after pauses pull the level down. Here, it finds the speech at the third syllable (500 ms).
  Code: `let audio = concat(&[tone(1000), silence(1000)]);`

### `src-tauri/src/recording.rs`

- This stops the recording that runs now. It waits until the last segments are in the queue for transcription. Then it returns the meeting that the recording belonged to.
  Code: `pub fn stop_recording(store: &Store, recorder: &Recorder) -> Result<Option<i64>, Record...`
- This stops the recording that runs now, but only if it belongs to `meeting_id`. So a stop for one recording never ends a different recording that started after it. The check and the stop happen as one step, while the recorder is locked. So a new recording cannot start between the check and the stop. It returns the meeting that it stopped, or nothing.
  Code: `pub fn stop_recording_of(`
- This gives the moment that a mark saves: the open meeting, and how much audio it has. It fails when nothing records, so a mark never goes into a meeting that stopped.
  Code: `pub fn moment(`

### `src-tauri/src/recording/clock.rs`

- Transcript times count samples of audio, not time on a clock. A Mac that sleeps, or a capture that drops audio, makes the two different. So a mark uses the same count (#395). The two sources share this clock, and the one that is further ahead sets it.
  Code: `self.0.fetch_max(samples, Ordering::Relaxed);`

### `src-tauri/src/marks.rs`

- You click after you hear something important. So a mark covers the 30 seconds before the click, and the line that someone says at the click. The database keeps only the time of the click. The covered lines are worked out each time. So a line that arrives late, an edit, and the removal of echo need no extra code.
  Code: `const BEFORE_CLICK_MS: i64 = 30_000;`

### `src-tauri/src/recording/pipeline.rs`

- This makes the transcription of this pipeline favor the words in `keywords`.
  Code: `pub fn with_keywords(mut self, keywords: Option<Arc<CString>>) -> Self`
- This turns captured buffers into transcription jobs until the capture closes.
  - When the recording keeps its audio, the pipeline first gives the 16 kHz audio to `kept`.
  - While a segment is open, the pipeline also asks for a preview of it about once a second, one at a time. When the segment closes, the pipeline clears the preview.
  - `resampler` starts at the first rate of the capture. When a buffer comes at a different rate, the pipeline replaces the resampler. It first empties the old one, so later segments keep their timing.

  Code: `pub fn run_pipeline(`, `struct Listener`, and `fn follow_rate(`

### `src-tauri/src/recording/previews.rs`

- This decides if it is time to send a preview of the open segment. The segment starts at `start`, and it is now `len` samples long. A preview goes out when a second has passed since the last one, the worker finished the last one, and the segment has more sound. A pause adds nothing, because it is cut off. This returns the flag to send with the preview.
  Code: `fn due(&mut self, start: u64, len: usize) -> Option<Arc<AtomicBool>>`

### `src-tauri/src/recording/tests.rs`

- In a test: the resampler holds back about 20 ms, which only a change of rate pushes out. So a kept file can be that much shorter than the audio that was sent.
  Code: `const KEPT_TOLERANCE: usize = 40 * 16;`

### `src-tauri/src/recording/start.rs`

- The pipeline can fall behind by 256 buffers before the capture drops audio. That is about 2.5 seconds, with the usual buffers of 10 ms.
  Code: `const CAPTURE_BACKLOG: usize = 256;`
- This starts every source that it can. It records the meeting if at least one source works. `transcription` is the worker and the engine for the segments of this recording, or the reason why transcription cannot run. Earshot Notes marks the meeting as recording only after a capture runs. So if the start fails, the meeting does not change.
  Code: `pub fn start_recording(`
- The vocabulary does not allow control characters. So the terms never hold a NUL.
  Code: `fn keywords(`

### `src-tauri/src/recordings.rs`

- The writer can fall behind by 1024 buffers before audio is dropped from the file. That is about 10 seconds, with the usual buffers of 10 ms.
  Code: `const BACKLOG: usize = 1024;`
- The writer updates the header of the file after this many samples (2 seconds). So a crash loses at most this much.
  Code: `const FLUSH_EVERY: u64 = 2 * SAMPLE_RATE as u64;`
- The app never replaces the file of an earlier recording. `create_new` refuses to do that.
  Code: `let file = File::options().write(true).create_new(true).open(&path)?;`
- This is the kept audio of one source. The pipeline sends samples to it and does not wait. When the recording ends, `finish` completes the file.
  Code: `pub struct KeptAudio`
- This gives samples to the writer. It never waits. When the writer is behind, the samples are dropped. Later, the writer puts silence in their place.
  Code: `pub fn push(&mut self, samples: &[f32])`
- The recording is over now, so a wait is fine. The code gives the writer any silence that it still owes.
  Code: `if let Some(chunks) = self.chunks.take()`

## Changes

- 2026-12-16: Merged from `20261202-recording-pipeline-notes.md`.
