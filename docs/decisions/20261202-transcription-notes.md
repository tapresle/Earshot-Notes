# Transcription: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These notes were once comments in the code. The code has no comments now (see [Ban code comments](20261202-no-code-comments.md)). Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line that the comment sat above, as it read on 2026-12-02. When you change that code, change or remove its note here.

## Decisions

### `src-tauri/crates/needle-sys/src/lib.rs`

- These are the raw bindings to `vendor/cactus/<platform>/cactus.h`. The engine keeps one model of each kind (text and speech) for the whole process. The model is not safe to use from two threads at the same time. A negative return value means a failure, and `cactus_last_error` returns the reason. Code that calls this library must make the calls one at a time.
  Code: the whole file

### `src-tauri/crates/whisper-sys/build.rs`

- The app loads the library when it runs. The library is not linked into the app. So if the library is missing, only Whisper fails. Debug builds can load it from the vendor folder, where `scripts/build-whisper.sh` puts it.
  Code: `let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());`

### `src-tauri/crates/whisper-sys/native/earshot_whisper.c`

- Whisper uses beam search with five beams. That is the default of `whisper-cli`, and the comparison in #25 measured it.
  Code: `static const int BEAM_SIZE = 5;`
- This stops whisper.cpp and ggml from writing to stderr. It remembers the last error, so a failed load can tell why.
  Code: `static void on_log(enum ggml_log_level level, const char *text, void *user_data)`

### `src-tauri/crates/whisper-sys/src/lib.rs`

- This loads `libearshot_whisper.dylib` and connects to the functions in `native/earshot_whisper.h`. The app opens the library with `dlopen` the first time it uses Whisper. The library is not linked. So the app still starts and transcribes with Whistle when the library is missing. After it opens, the library stays loaded until the process ends. ggml keeps global data that would point to nothing after an unload.
  Code: the whole file
- This is where `scripts/build-whisper.sh` puts the library. Only debug builds look there. So an app that ships never loads code from outside its bundle.
  Code: `pub const VENDOR_LIBRARY: &str = env!("EARSHOT_WHISPER_VENDOR_LIBRARY");`

### `src-tauri/src/models/transcription.rs`

- This is the choice of transcription model: Whistle, which comes with the app, or Whisper large-v3-turbo, which you download into the models folder (#25). Unlike summary models, Whisper has no row in the models table. It is installed when its checked file is in the models folder. The download writes to a `.part` file, and renames it only after it checks the size and checksum. So a file at the final path is always a checked file.
  Code: the whole file
- This gives the ID of the chosen model. Whisper counts only while its file is there. So if the file is deleted, Earshot Notes uses Whistle.
  Code: `pub fn selected_id(store: &Store, models_dir: &Path) -> Result<&'static str, StoreError>`
- This deletes the file of Whisper, and any part of a download, and goes back to Whistle. A recording that runs now keeps the model that it loaded, until it has no work.
  Code: `pub fn remove_whisper(store: &Store, models_dir: &Path) -> Result<(), RemoveError>`

### `src-tauri/src/transcribe/cleanup.rs`

- This removes filler words such as "um" and "uh" from the text. People really say them. But they fill the transcript, the context for chat, and the input for summaries with noise. Both engines write them. Both write a spoken "uh" as "ah", so "ah" counts too. Only whole words go: "umbrella" and "uh-huh" stay.
  Code: the whole file
- This also catches long forms, such as "ummm", "uhhh", "hmmm", and "mmm". It does not catch "err", which is a real word.
  Code: `let mut collapsed: Vec<char> = word.chars().collect();`
- This splits "so," into "so" and ",". A hyphen or an apostrophe inside a word stays with the word. So "uh-huh" is never a filler.
  Code: `fn split_trailing_punctuation(token: &str) -> (&str, &str)`

### `src-tauri/src/transcribe/echo.rs`

- This finds echo. Without headphones, the microphone also hears the call from the speakers. So the words of the other people come back a moment later as "Me". This code compares text, not audio. A "Me" segment is an echo when most of its words are in what the other people said at about the same time, in the same order. A segment can mix your words with echo. Then Earshot Notes keeps your words, and removes the parts that repeat the other people (`without_echo`). Sometimes speech recognition hears the echo too differently to match. That echo stays. To remove echo from the audio itself would fix that (#88).
  Code: the whole file
- An echo and its source can be up to 2 seconds apart, in addition to any overlap. Each source closes its segments on its own pauses, so the segments do not start and end at the same times.
  Code: `pub const WINDOW_MS: i64 = 2000;`
- Earshot Notes keeps segments shorter than 3 words. When you say "yeah" or "okay", it often matches the words of another person by chance.
  Code: `const MIN_WORDS: usize = 3;`
- At least 70% of the words of a "Me" segment must be in the words of the other people, in the same order. Speech recognition hears an echo a little differently from the original. So some words can be different.
  Code: `const MIN_COVERAGE: f32 = 0.7;`
- Inside a segment, Earshot Notes removes only a repeat of 4 or more words in a row. Shorter repeats, such as "send the report", match by chance too often.
  Code: `const MIN_RUN_WORDS: usize = 4;`
- Two matched words can be up to 2 words apart and still be in the same repeat. This allows for a word that speech recognition heard differently.
  Code: `const RUN_GAP: usize = 2;`
- This gives the length of the longest list of words that both lists have in the same order. Segments are at most 28 seconds long, so both lists stay short.
  Code: `fn common_subsequence(a: &[String], b: &[String]) -> usize`

### `src-tauri/src/transcribe/phantom.rs`

- This finds phrases that the engines invent from clips with little real speech. A clip can be mostly silence, a cough, or noise from the call. Whistle and Whisper then often reply with a common phrase such as "Thank you." Neither engine tells how sure it is. So Earshot Notes drops a phrase on the list only when its clip was weak. It keeps the same phrase from a clear clip.
  Code: the whole file
- Less than 300 ms of speech is too little to trust a phrase on the list.
  Code: `const WEAK_SPEECH_MS: u64 = 300;`
- This is speech that was only a little louder than the limit. A quiet person on a call measures about 1.7, so this value stays below that.
  Code: `const WEAK_MARGIN: f32 = 1.5;`
- These are phrases that the engines invent, after `normalize`. A phrase said many times, such as "you you you" or "bye bye", counts too.
  Code: `const PHRASES: &[&str] = &[`
- Whisper learned credits from videos with subtitles. So it can write "Subtitles by" and then any name, such as "Subtitles by the community".
  Code: `const PREFIXES: &[&str] = &["subtitles by"];`

### `src-tauri/src/transcribe/whisper.rs`

- This is a safe wrapper over Whisper, through whisper.cpp (`whisper-sys`). Whisper is the optional transcription model (#25). whisper.cpp does not keep one model for the whole process, as needle does. But one loaded model uses most of a gigabyte. So the transcription worker owns at most one. `Whisper` can move to another thread (`Send`), but two threads cannot share it (not `Sync`). To transcribe takes `&mut self`.
  Code: the whole file
- Only one thread uses the model at a time (`&mut self`). whisper.cpp does not tie a context to the thread that made it. So it is safe to move the model to another thread.
  Code: `unsafe impl Send for Whisper {}`
- This opens the library one time for each process. It opens it from the `Frameworks` folder of the app bundle. Debug builds open it from the vendor folder.
  Code: `fn library() -> Result<Library, WhisperError>`
- Whisper describes sounds that it cannot write as words, in brackets or parentheses, such as `[BLANK_AUDIO]` or `(clicking)`. They are not speech, so Earshot Notes removes them.
  Code: `fn strip_sound_labels(text: &str) -> String`

### `src-tauri/src/transcribe/whistle.rs`

- This is a safe wrapper over the Whistle speech model of the Cactus engine. The engine holds one speech model for the whole process, and it is not safe to use from two threads at the same time. `Whistle` makes this safe. Only one `Whistle` can exist at a time. It can move to another thread (`Send`), but two threads cannot share it (not `Sync`). To transcribe takes `&mut self`. So one owner, the transcription worker, makes every call one at a time.
  Code: the whole file
- When the engine finds the language of each clip itself, it reads short or quiet call audio as other languages. So every clip is transcribed as English.
  Code: `const LANGUAGE: &CStr = c"en";`
- This makes `Whistle` `Send` but not `Sync`. The thread that owns it can move it, but never share it.
  Code: `_not_sync: PhantomData<Cell<()>>,`
- If any step below fails, this guard frees the slot.
  Code: `let guard = Self`
- The engine copies the model during the call. So `cact` can be dropped after it.
  Code: `let code = unsafe { needle_sys::cactus_load(cact.as_ptr(), cact.len() as u64) };`
- When a buffer is too small, the call fails and tells the size that it needs.
  Code: `capacity = retry_capacity(&last_error(), capacity)?;`
- A size that does not make the buffer larger would make the code try again forever. So Earshot Notes tries again only with a larger size.
  Code: `Some(needed) if needed > capacity => Ok(needed),`

### `src-tauri/src/transcribe/worker.rs`

- This shows a preview of the text for the segment that is still open in `job` (#169). It runs only when no segment waits. If its segment closes first, the worker drops it. The worker clears `pending` when it finishes the preview or drops it. It clears the flag before it sends the preview, so a listener that gets the preview can always send the next one (#295). So each pipeline sends only one preview at a time.
  Code: `Preview { job: Job, pending: Arc<AtomicBool> },`
- This tells if Whisper runs on the GPU. Tests on CI turn it off.
  Code: `pub use_gpu: bool,`
- This loads the first model in the list that works, then starts the worker. `on_result` runs on the worker thread for every segment with speech in it, after the fillers are removed (see `cleanup`). It does not run for segments with only fillers, or for phrases that were probably invented (see `phantom`). `on_preview` runs for every preview that is shown or cleared, cleaned in the same way.
  Code: `pub fn spawn<F, P>(`
- After a shutdown is in the queue, the worker skips the jobs before it. That is what would happen if the app closed while they waited.
  Code: `if shutting_down.load(Ordering::Acquire)`
- Never write the text itself to the log.
  Code: `Ok(t) if is_phantom(&t.text, job.speech) => log::debug!(`
- If `engine` is Whisper, this loads it now, which takes a few seconds. So no recording waits for it. Then it stays loaded, like Whistle. If `engine` is Whistle, this frees the memory that Whisper used.
  Code: `pub fn preload(&self, engine: &Engine)`
- This frees the models before the app closes, skips the jobs in the queue, and waits up to `timeout` for the worker to confirm. If a model is still loaded when the app closes, the Metal part of ggml stops the process with a crash.
  Code: `pub fn shutdown(&self, timeout: Duration)`
- This holds the messages to the worker in order. Previews are different: they wait until nothing else is in the queue. Each source keeps only its latest preview. If the segment of that source closes first, the worker drops the preview.
  Code: `struct Inbox`
- This remembers a Whisper model that failed to load. So later jobs do not try it again until the next preload.
  Code: `failed: Option<Arc<PathBuf>>,`
- This transcribes with the engine of the job. If the Whisper model does not load, the job runs on Whistle instead, so the meeting still gets a transcript. `job.engine` then says Whistle.
  Code: `fn transcribe(&mut self, job: &mut Job) -> Result<Transcription, String>`
- This tries each model in the list that exists, in order. So a newer model in your models folder comes first. If that model is damaged, Earshot Notes uses the copy that comes with the app.
  Code: `pub fn load_first(candidates: &[PathBuf]) -> Result<(Whistle, PathBuf), WhistleError>`

### `src-tauri/tests/whisper.rs`

- In a test: whisper.cpp and llama.cpp each have a copy of ggml. The copy of Whisper is in its own library, with hidden names. So both engines work in one process.
  Code: `#[test]`

### `src-tauri/tests/whistle.rs`

- In a test: the engine allows one speech model in each process. So the tests take turns.
  Code: `static ENGINE: Mutex<()> = Mutex::new(());`
- In a test: the fixture says invented names. Without keywords, Whistle heard "Bluef in leisure". The fixture was made with this command:

  ```bash
  say -v Samantha -o tests/fixtures/speech-vocabulary.wav --data-format=LEI16@16000 "We moved the quarterly invoices over to Bluefin Ledger yesterday, and Corvina approved the export."
  ```

  Code: `#[test]`
- In a test: this is what the microphone hears of `clean` from the speakers. It is `gain` of the sound, 250 ms late, with a reflection after 40 ms and some noise. It is synthetic, so it is the same on every run.
  Code: `fn echo_of(clean: &[f32], gain: f32) -> Vec<f32>`
- In a test: the fixtures say fillers. Both engines write the fillers ("Um, so, ah, ..."). The fixtures were made with these commands:

  ```bash
  say -v Samantha -o tests/fixtures/speech-fillers.wav --data-format=LEI16@16000 "Um, so, uh, the deploy went out on Friday."
  ```

  ```bash
  say -v Samantha -o tests/fixtures/speech-only-fillers.wav --data-format=LEI16@16000 "Um. Uh. Hmm."
  ```

  Code: `fn assert_removes_fillers(engine: Engine)`
