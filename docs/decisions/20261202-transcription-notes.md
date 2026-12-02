# Transcription: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/crates/needle-sys/src/lib.rs`

- `File overview`: Raw bindings to `vendor/cactus/<platform>/cactus.h`. The engine keeps one process-global, non-thread-safe model per kind (text and speech). Negative return values signal failure; `cactus_last_error` returns the reason. Callers must serialize every call into this library.

### `src-tauri/crates/whisper-sys/build.rs`

- `let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());`: The library is loaded at run time, not linked, so a missing one fails only when Whisper is used. Debug builds can load it from the vendor folder, where scripts/build-whisper.sh puts it.

### `src-tauri/crates/whisper-sys/native/earshot_whisper.c`

- `static const int BEAM_SIZE = 5;`: Beam search with five beams, as whisper-cli runs by default, which is what the #25 comparison measured.
- `static void on_log(enum ggml_log_level level, const char *text, void *user_data)`: Keeps whisper.cpp and ggml quiet on stderr, and remembers the last error so a failed load can say why.

### `src-tauri/crates/whisper-sys/src/lib.rs`

- `File overview`: Loads `libearshot_whisper.dylib` and binds the functions in `native/earshot_whisper.h`. The library is opened with `dlopen` when Whisper is first used, rather than linked, so the app starts and transcribes with Whistle even when the library is missing. It stays loaded for the life of the process: ggml keeps global state that unloading would leave dangling.
- `pub const VENDOR_LIBRARY: &str = env!("EARSHOT_WHISPER_VENDOR_LIBRARY");`: Where `scripts/build-whisper.sh` puts the library. Only debug builds look there, so a shipped app never loads code from outside its bundle.

### `src-tauri/src/models/transcription.rs`

- `File overview`: The transcription model choice: Whistle, bundled, or Whisper large-v3-turbo, downloaded into the models folder (#25). Whisper isn't recorded in the models table like summary models: it's installed when its verified file is in the models folder. The download writes to a `.part` file and renames it only after checking the size and checksum, so a file at the final path is always a verified one.
- `pub fn selected_id(store: &Store, models_dir: &Path) -> Result<&'static str, StoreError>`: The id of the chosen model. Whisper counts only while its file is there, so a deleted file falls back to Whistle.
- `pub fn remove_whisper(store: &Store, models_dir: &Path) -> Result<(), RemoveError>`: Deletes Whisper's file, and any partial download, and goes back to Whistle. A recording in progress keeps the model it loaded until it's idle.

### `src-tauri/src/transcribe/cleanup.rs`

- `File overview`: Removes filler words such as "um" and "uh" from transcribed text. People really say them, but they clutter the transcript, the chat context, and the summary input. Both engines write them out, and both spell a spoken "uh" as "ah", so "ah" counts too. Only whole words go: "umbrella" and "uh-huh" stay.
- `let mut collapsed: Vec<char> = word.chars().collect();`: "ummm", "uhhh", "hmmm", "mmm". Not "err", which is a word.
- `fn split_trailing_punctuation(token: &str) -> (&str, &str)`: Splits "so," into "so" and ",". A hyphen or apostrophe inside a word stays with it, so "uh-huh" is never a filler.

### `src-tauri/src/transcribe/echo.rs`

- `File overview`: Recognizes echo: without headphones, the microphone also picks up the call from the speakers, so participants' words come back a moment later as "Me". This compares text, not audio. A "Me" segment is an echo when most of its words appear, in order, in what participants said around the same time. A segment that mixes your words with echo keeps your words: runs that repeat the participants are removed ([`without_echo`]). Echo that speech recognition heard too differently to match stays; cancelling echo in the audio would handle that (#88).
- `pub const WINDOW_MS: i64 = 2000;`: How far apart in time an echo and its source can be, beyond overlapping. Each source closes its segments on its own pauses, so boundaries differ.
- `const MIN_WORDS: usize = 3;`: Segments shorter than this are kept: "yeah" or "okay" from you often matches a participant's by chance.
- `const MIN_COVERAGE: f32 = 0.7;`: The share of a "Me" segment's words that must appear, in order, in the participants' words. Speech recognition hears an echo slightly differently from the original, so this allows for some changed words.
- `const MIN_RUN_WORDS: usize = 4;`: The shortest run of repeated words removed from inside a segment. Shorter runs, such as "send the report", match by chance too often.
- `const RUN_GAP: usize = 2;`: How far apart, in words, two matched words can be and still belong to one run. Allows for a word speech recognition heard differently.
- `fn common_subsequence(a: &[String], b: &[String]) -> usize`: The length of the longest common subsequence of two word lists. Segments are at most 28 seconds, so both lists stay short.

### `src-tauri/src/transcribe/phantom.rs`

- `File overview`: Catches phrases the engines invent from clips with little real speech. Given a clip that is mostly silence, a cough, or call noise, Whistle and Whisper tend to reply with a common phrase such as "Thank you." Neither reports confidence, so a phrase on the list is dropped only when its clip was weak. The same phrase from a clear clip is kept.
- `const WEAK_SPEECH_MS: u64 = 300;`: Less speech than this is too little to trust a listed phrase.
- `const WEAK_MARGIN: f32 = 1.5;`: Speech that only just cleared its threshold. A quiet call participant measures about 1.7, so this stays below that.
- `const PHRASES: &[&str] = &[`: Phrases the engines invent, after `normalize`. A phrase repeated, such as "you you you" or "bye bye", counts too.
- `const PREFIXES: &[&str] = &["subtitles by"];`: Credits Whisper learned from subtitled videos, followed by any name, such as "Subtitles by the community".

### `src-tauri/src/transcribe/whisper.rs`

- `File overview`: Safe wrapper over Whisper through whisper.cpp (`whisper-sys`), the optional transcription model (#25). Unlike needle, whisper.cpp keeps no process-global model, but one loaded model takes most of a gigabyte, so the transcription worker owns at most one. [`Whisper`] is `Send` but not `Sync`, and transcription takes `&mut self`.
- `unsafe impl Send for Whisper {}`: The model is used from one thread at a time (`&mut self`), and whisper.cpp doesn't tie a context to the thread that created it.
- `fn library() -> Result<Library, WhisperError>`: Opens the library once per process, from the app bundle's `Frameworks` folder, or in debug builds from the vendor folder.
- `fn strip_sound_labels(text: &str) -> String`: Whisper describes sounds it can't transcribe in brackets or parentheses, such as `[BLANK_AUDIO]` or `(clicking)`. They aren't speech, so they go.

### `src-tauri/src/transcribe/whistle.rs`

- `File overview`: Safe wrapper over the Cactus engine's Whistle speech model. The engine holds one process-global, non-thread-safe speech model. [`Whistle`] enforces that: only one instance can exist at a time, it is `Send` but not `Sync`, and transcription takes `&mut self`, so a single owner (the transcription worker) serializes every call.
- `const LANGUAGE: &CStr = c"en";`: Detecting the language per clip misreads short or quiet call audio as other languages, so every clip is transcribed as English.
- `_not_sync: PhantomData<Cell<()>>,`: Send but not Sync: the owning thread may move it, but never share it.
- `let guard = Self`: Release the slot on every failure path below.
- `let code = unsafe { needle_sys::cactus_load(cact.as_ptr(), cact.len() as u64) };`: The engine copies the model during the call; `cact` can drop afterward.
- `capacity = retry_capacity(&last_error(), capacity)?;`: A buffer that is too small fails with the size it needs.
- `Some(needed) if needed > capacity => Ok(needed),`: A size that wouldn't grow the buffer would retry forever.

### `src-tauri/src/transcribe/worker.rs`

- `Preview { job: Job, pending: Arc<AtomicBool> },`: Show tentative text for the open segment in `job` (#169). Runs only when no segment is waiting, and is dropped if its segment closes first. The worker clears `pending` once it has shown or dropped the preview, so a pipeline sends one at a time.
- `pub use_gpu: bool,`: Whether Whisper runs on the GPU. Tests on CI turn it off.
- `pub fn spawn<F, P>(`: Loads the first candidate model that works, then starts the worker. `on_result` runs on the worker thread for every segment that contains speech, with fillers removed (see `cleanup`), except segments with only fillers and likely phantom phrases (see `phantom`). `on_preview` runs for every preview shown or cleared, cleaned the same way.
- `if shutting_down.load(Ordering::Acquire)`: Once a shutdown is queued, the jobs before it are skipped, as they would be if the app exited with them waiting.
- `Ok(t) if is_phantom(&t.text, job.speech) => log::debug!(`: Never log the text itself.
- `pub fn preload(&self, engine: &Engine)`: Loads `engine` now if it's Whisper, which takes a few seconds, so no recording waits for it; it then stays loaded, like Whistle. For Whistle, frees Whisper's memory instead.
- `pub fn shutdown(&self, timeout: Duration)`: Frees the models before the app exits, skipping queued jobs, and waits up to `timeout` for the worker to confirm. ggml's Metal backend aborts the process at exit if a model is still loaded.
- `struct Inbox`: The worker's messages in order, except previews, which wait until nothing else is queued. Each source keeps only its latest preview, and a preview is dropped when its source's segment closes first.
- `failed: Option<Arc<PathBuf>>,`: A Whisper model that failed to load, so later jobs don't retry it until the next preload.
- `fn transcribe(&mut self, job: &mut Job) -> Result<Transcription, String>`: Transcribes on the job's engine. A Whisper job runs on Whistle instead when its model won't load, so the meeting is still transcribed; `job.engine` then says Whistle.
- `pub fn load_first(candidates: &[PathBuf]) -> Result<(Whistle, PathBuf), WhistleError>`: Tries each existing candidate in order, so a newer model in the user's models folder takes precedence and a damaged one falls back to the bundled copy.

### `src-tauri/tests/whisper.rs`

- `#[test]`: whisper.cpp and llama.cpp each carry a copy of ggml. Whisper's lives in its own library with hidden symbols, so both engines work in one process.

### `src-tauri/tests/whistle.rs`

- `static ENGINE: Mutex<()> = Mutex::new(());`: The engine allows one speech model per process, so tests take turns.
- `#[test]`: The fixture says invented names, generated with `say -v Samantha -o tests/fixtures/speech-vocabulary.wav --data-format=LEI16@16000 "We moved the quarterly invoices over to Bluefin Ledger yesterday, and Corvina approved the export."`. Without keywords, Whistle heard "Bluef in leisure".
- `fn echo_of(clean: &[f32], gain: f32) -> Vec<f32>`: What the microphone hears of `clean` from the speakers: `gain` of it, 250 ms late, with a 40 ms reflection and some noise. Synthetic, so it's the same every run.
- `fn assert_removes_fillers(engine: Engine)`: The fixtures say fillers, generated with `say -v Samantha -o tests/fixtures/speech-fillers.wav --data-format=LEI16@16000 "Um, so, uh, the deploy went out on Friday."` and `say -v Samantha -o tests/fixtures/speech-only-fillers.wav --data-format=LEI16@16000 "Um. Uh. Hmm."`. Both engines write the fillers out ("Um, so, ah, ...").
