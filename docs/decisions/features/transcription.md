# Transcription

## Notes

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

### `src-tauri/src/corrections.rs`

- The edit is already saved when this looks for an offer. So a failure here goes to the log, and the edit still succeeds.
  Code: `let offer = offer(store, &edit).unwrap_or_else(|error| {`

### `src-tauri/src/corrections/lesson.rs`

- This compares a line before and after your edit, and finds a **Heard as** entry in the change. It gives an entry only for one short run of words. A rewritten sentence would never match again.
  Code: `pub fn lesson(previous: &str, heard: &str, edited: &str) -> Option<Lesson>`
- The entry alone must make your edit from the old text. This refuses an entry that would also change another word of the same line.
  Code: `let makes_the_edit = rule.apply(&previous) == edited;`
- The vocabulary reads the words that transcription heard, not the text you see. When an earlier correction made the word that you replaced, an entry for it would never match.
  Code: `let was_heard = rule.apply(heard) != heard;`
- When the old and new words have a word in common, you made two separate changes. One entry for both would be wrong.
  Code: `fn shares_a_word(&self) -> bool`
- A change from "I'll" to "I'd" would become an entry that turns every "ll" into "d". A change from 3.5 to 3.6 would turn every 5 into a 6. So this refuses a change that punctuation joins to another word or number. The one exception is a change before "'s", because a name often has that ending.
  Code: `fn splits_a_word(&self) -> bool`
- A number is not a mishearing of a name. An entry from 5 to 6 would also change the 5 in 3.5. So this refuses an entry for a number.
  Code: `fn replaces_a_number(&self) -> bool`
- When no other word of the line stays, this makes no offer. A count of words cannot separate a rewrite, such as "Sounds good" to "That works", from a short name, such as "Cora vina" to "Corvina". The "s" in "It's" belongs to the changed word, so it does not count as a word that stays.
  Code: `fn rewrites_the_line(&self) -> bool`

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
  Code: `pending: Arc<AtomicBool>,`
- This tells if Whisper runs on the GPU. Tests on CI turn it off.
  Code: `pub use_gpu: bool,`
- This loads Whistle from `model`, then starts the worker. If Whistle does not load, the worker does not start. The error names the path of `model`. `on_result` runs on the worker thread for every segment with speech in it, after the fillers are removed (see `cleanup`). It does not run for segments with only fillers, or for phrases that were probably invented (see `phantom`). `on_preview` runs for every preview that is shown or cleared, cleaned in the same way.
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

## Decisions

### How to link the transcription engine

#### Context

The plan was to build needle from its source code, and to make the Rust bindings with `bindgen`. But the GitHub repository of needle holds only the Python package. The engine itself comes as ready-made files (prebuilt binaries) on Hugging Face (`Cactus-Compute/needle3`, Apache-2.0). For each platform, including `windows-x86_64` and `linux-x86_64`, there is:

- a static library.
- a shared library.
- the header, `needle.h`.

#### Decision

- Link `macos-arm64/libneedle.a` into the app (statically), through a `needle-sys` crate. The crate declares the functions by hand with `extern "C"`. The header has only about 10 functions, so `bindgen` does not earn its cost to the build.
- `scripts/fetch-native.sh` downloads the library and `whistle.cact`. It gets each at a pinned Hugging Face revision, and checks its SHA-256 checksum. The repository holds neither file. It holds only the header and the license, under `src-tauri/vendor/needle/`.

#### Findings from the spike

- The library runs only on arm64. It needs only libc and libc++. It has no network symbols and no URLs.
- Results with engine 3.1.0 and Whistle 2.0.0 on an M-series Mac:
  - The model loaded in 4 ms.
  - A clip of 4.3 s took about 21 ms.
  - A clip of 30 s took about 99 ms.
- A clip longer than 30 s gives an error. Silence gives an empty text and an empty language.
- When the output buffer is too small, `needle_transcribe` cuts the text short, says nothing, and still reports success. The wrapper finds a full buffer, and tries again with a larger one.

#### Consequences

- You cannot change or audit the source code of the engine. But the static link and the pinned checksums make sure that each build has the same binary.
- The macos-arm64 `libneedle.a` (engine 3.1.0) was compiled for macOS 26. So the app needs macOS 26 or later. Before 2026-10-03, the minimum was 14.4. To lower it, you need a build of the engine for an older macOS.
- To move to a new version, change the pins in `scripts/fetch-native.sh`. The planned update feature uses this.

#### Update: the Cactus engine (#191)

On 2026-11-05 the company removed the needle files from `Cactus-Compute/needle3`. Now it publishes the engine as the Cactus engine, in `Cactus-Compute/cactus`, with one folder for each version. So #191 moved the app to Cactus engine 4.2.2. The decision above stays the same: a prebuilt static library, linked through `needle-sys`, with a pinned checksum. Some details changed:

- The library is now `releases/4.2.2/macos-arm64/libcactus.a`. The header (`cactus.h`) and the license are in `src-tauri/vendor/cactus/`.
- The functions that the app calls have the same signatures, but their names start with `cactus_`.
- When the output buffer is too small, engine 4 now fails, and gives the size that it needs. It does not cut the text short. So the Whistle wrapper tries again one time, at that size.
- Engine 4.2.2 is compiled for macOS 27.2. But it calls only functions of the C and C++ standard libraries that macOS 26 has. So the app still needs only macOS 26.
- `scripts/fetch-native.sh` keeps the `NEEDLE_` names of its variables, because the weekly check of upstream versions finds the pin of the engine by those names.

### Transcription models to offer

#### Context

Earshot Notes comes with Whistle, which runs on the needle engine. Whistle is very small and fast. But it makes many errors in two cases:

- technical terms.
- call audio. Call apps make the sound only as good as a phone.

#25 looked for a model that makes fewer errors. The model had to:

- run on the device.
- fit the GPL 3.0 license of Earshot.
- run on Windows and Linux as well as macOS, because Earshot can support them later.

#### Decision

Offer Whisper large-v3-turbo (`ggml-large-v3-turbo-q5_0.bin`, 574 MB) as a download that you can choose. It runs through whisper.cpp, which the build makes from source code at a pinned release. Whistle stays in the app and stays the default. So transcription works from the first launch.

#### Evidence

From [`docs/benchmarks/20261009-transcription-models.md`](../../benchmarks/20261009-transcription-models.md):

- Word errors on synthetic speech: 10.9% for clean audio, and 12.8% at phone quality. Whistle had 23.1% and 26.6%.
- At phone quality, turbo got 18 of 26 technical terms right. Whistle got 7.
- On a real call of two hours, Whistle mangled technical phrases and questions from the other side. Turbo transcribed them.
- On Metal on an M5 Max, it ran about 39 times faster than real time. It used less than 1 GB of memory.

#### Alternatives considered

- **The main engine of Cactus (Whisper, Moonshine, and Parakeet, as Cactus publishes them):** Only these groups can use it under its license: people, small organizations, schools, and non-profits. So it cannot ship in Earshot, which is GPL-3.0-only. Only Whistle runs on needle.
- **FluidAudio (Parakeet on the Neural Engine of Apple):** It is fast and under Apache 2.0. But it runs only on Apple platforms. So Windows and Linux would need a second engine.
- **sherpa-onnx (Parakeet, Whisper, and more):** It runs on all three systems and is under Apache 2.0. But it ships ONNX Runtime, which is a large dependency. It was the backup if Whisper did not do well.
- **Whisper small:** It is 190 MB, and about 3.5 times faster on the CPU. But it makes clearly more errors (17.6% and 19.4%). The Mac does not offer it. Look at it again as the fallback for Windows and Linux computers whose CPUs are too slow for turbo.
- **The Q8_0 file of turbo (874 MB):** #112 measured it on the same synthetic speech. It made no fewer errors than Q5_0 (10.4% and 13.0% word errors, and 17 of 26 terms at phone quality). But it is a download 300 MB larger, and it uses about 0.3 GB more memory.
- **Whisper as the default:** It makes fewer errors. But you would have to download 574 MB before your first recording. So **Settings** offers it instead.

#### Consequences

- whisper.cpp (MIT) becomes a native dependency. The build makes it from source code for each platform. It has a small C interface, and a binding like `needle-sys`. Its license joins the notices in the app. The Whisper weights (MIT) are not in the app. They download from Hugging Face, like the summary models.
- whisper.cpp and llama.cpp each include ggml. One binary cannot link two copies of ggml. So whisper.cpp is a separate dynamic library. It exports only the C interface of Earshot. The app bundle holds it, and the app opens it when you first use Whisper. The library adds about 6.6 MB to the app.
- The app downloads, pins, and checks the model the same way as the summary models. You choose it in **Settings**.
- Whisper has no keyword biasing. So the app does not send the terms of your vocabulary to it. A prompt that listed the terms made it a little worse. **Heard as** corrections and the spellings in summaries still apply.
- When you choose Whisper, it loads when the app starts, and it stays loaded, the same as Whistle. So no recording waits for it (it takes about 3 seconds to load). This keeps about 1 GB of memory in use while the app is open. **Settings** tells you this.
- On quiet clips, Whisper writes sound labels such as `[BLANK_AUDIO]`. Earshot removes them. Like Whistle, Whisper also invents "Thank you.". The phantom filter that the app already had catches it.
- The README, the website, and the app describe both models, with the main results from the benchmark.

#### Update: the Cactus engine (#191)

Since #191, the app uses the Cactus engine 4.2.2. This is the new name of needle, not the main Cactus engine that this record rejects. Its license is Apache 2.0, with no limit on who can use it. On 2026-12-06, Cactus named only Whistle as its speech model. So this change does not give Earshot other transcription models. See [How to link the transcription engine](transcription.md#how-to-link-the-transcription-engine).

### When an edit becomes a vocabulary entry

After you edit a line, the app can offer the change as a **Heard as** entry. It makes the offer only for one short run of words, only when another word of the line stays, and only when the entry makes the same change. The offer shows how many lines and meetings would change. The app adds nothing until you accept.

Options considered:

- **Add the entry automatically.** A common word can be a bad entry. "Dana" heard as "data" would change every "data" in every meeting, and you would not see it first.
- **Make an offer for every edit.** A rewritten sentence is not a mishearing, and as an entry it would never match again. A part of a word or a number would change words that have nothing to do with the edit.
- **Make an offer for a whole line when it is short.** "Cora vina" to "Corvina" is a mishearing, and "Sounds good" to "That works" is a rewrite. Both have two words or fewer on each side, so a count of words cannot separate them. For a line that is only a name, you can add the entry in **Settings**.

## Changes

- 2026-10-03: Added "How to link the transcription engine".
- 2026-10-09: Added "Transcription models to offer".
- 2026-12-16: Merged from `20261202-transcription-notes.md`, `20261003-needle-prebuilt-static-engine.md`, `20261009-whisper-turbo-option.md`.
- 2026-12-23: Added "When an edit becomes a vocabulary entry".
- 2026-12-24: Changed "When an edit becomes a vocabulary entry": an edit that replaces the whole line gets no offer. Before, a line with a short side got one, so "Sounds good" to "That works" could change that reply in every meeting (#399).
