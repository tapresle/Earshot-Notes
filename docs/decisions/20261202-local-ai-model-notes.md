# Local AI model: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/llm/llama.rs`

- `pub const MAX_CONTEXT: usize = 32_768;`: Cap on the context window: enough for a couple of hours of meeting in one pass. Models with a large key-value cache set a lower limit in the registry.
- `llama_cpp_2::send_logs_to_tracing(LogOptions::default().with_logs_enabled(false));`: Silence llama.cpp's and ggml's (Metal's) diagnostic output.
- `fn threads() -> i32`: llama.cpp's default, but never more threads than cores. Its threads wait for each other by spinning, so one more thread than cores makes the model run about 80 times slower, as on 3-core CI runners.
- `Cpu,`: Everything on the CPU. For tests on machines whose GPU is slow, such as virtual CI runners; the app always uses the GPU.
- `pub const FAITHFUL: Sampling = Sampling`: Earshot's settings: a low temperature keeps notes faithful to the transcript, and a mild repeat penalty stops small models from looping.
- `pub const GEMMA_4: Sampling = Sampling`: Google's published settings for Gemma 4, from its `generation_config.json`.
- `let add_bos = vocab.should_add_bos() && !prompt.starts_with(&self.tokens.bos);`: Templates usually write the BOS token themselves; add it only if missing.
- `.with_offload_kqv(on_gpu)`: Without these, llama.cpp still moves the cache and large operations to the GPU.
- `struct Utf8Stream`: Reassembles UTF-8 text from token pieces, which can split a character.
- `Err(_) =>`: Invalid bytes can't become valid later; replace them.

### `src-tauri/src/llm/resident.rs`

- `pub enum KeepLoaded`: How long the model stays loaded after a request. Loading takes seconds, so keeping it saves that wait on the next request, at the cost of the model's memory while it's idle.
- `pub fn get(`: Returns `model`, loading it first if it isn't the loaded one, and calls `on_loading` before a load. Another loaded model is freed before the load starts, so two models never take memory at once.

### `src-tauri/src/llm/template.rs`

- `pub fn render(`: Renders the conversation with the generation prompt appended, ready for the model to write the assistant's reply. Templates that reject a system message get its instructions merged into the first user message instead.

### `src-tauri/src/llm/worker.rs`

- `File overview`: Runs one summary or chat question at a time on a background thread, which owns the model they share, and reports progress. The model stays loaded between requests for as long as `KeepLoaded` says.
- `pub fn shutdown(&self, timeout: Duration)`: Cancels any running summary or answer, frees the model, and waits up to `timeout` for the thread to confirm. ggml's Metal backend aborts the process at exit if a model is still loaded.
- `pub fn summarize_stopped(&self, meeting_id: i64)`: Summarizes a meeting that has just stopped recording, unless it already has a summary (#142). It waits behind the request in progress, if any, and reports a summary it can't start, except for a missing model, as `SummaryEvent::Failed`.
- `pub fn when_idle<T>(&self, f: impl FnOnce() -> T) -> Result<T, WorkerError>`: Runs `f` only while no summary or answer is being written, and keeps one from starting until it returns. Used to change models safely.
- `fn stopped_summary_job(store: &Store, meeting_id: i64) -> Result<Option<SummaryJob>, Wo...`: The summary for a meeting that stopped recording, or `None` when it needs none: it has a summary already, partial or not, or there's no model, which the meeting's Summary tab explains as it does when you click Summarize.
- `struct Inbox<'a>`: Runs jobs as they arrive, and frees the model once it has been idle for `idle_limit`. The worker thread's messages, and whether the app is quitting.
- `on_summary(event);`: Clear the slot before announcing, so the UI can start the next one.

### `src-tauri/src/models/download.rs`

- `File overview`: Downloads a known model with resume, progress, and checksum verification. This is the app's only network code, and it runs only when the user asks.
- `const STALL_LIMIT: Duration = Duration::from_secs(60);`: How long the server may send nothing before the download fails as a network error. The partial file is kept, so retrying resumes. ureq has no per-read timeout (`timeout_recv_body` bounds the whole body, which would cut off large models on slow connections), so stalls are detected here.
- `pub fn fetch_verified(`: Downloads `model` to `models_dir/<file name>` and verifies its size and checksum, returning the file's path. A partial download from an earlier attempt is resumed. The partial file is kept on cancellation or network failure so the next attempt resumes, and deleted if the finished file fails verification.
- `pub struct HttpFetch`: Fetches over HTTPS with ureq, following Hugging Face's redirect to its CDN.
- `#[test]`: Talks to the real Hugging Face CDN, so it's ignored by default. Run it with `cargo test --lib -- --ignored resumes_from_hugging_face`. It fetches only the last kilobyte of the test model fetched by scripts/fetch-native.sh.

### `src-tauri/src/models/manager.rs`

- `pub fn start<T: Send + 'static>(`: Runs `job` for `model` in the background, unless another download is running. Only one runs at a time, of any kind of model.

### `src-tauri/src/models/mod.rs`

- `pub const RUNTIME_VERSION: &str = "0.1.161";`: The llama-cpp-2 version this build runs, recorded as the minimum runtime of models known to work with it. Must match the exact version Cargo.toml pins.
- `pub context_limit: usize,`: Largest context, in tokens, to run the model with. Keeps the key-value cache of larger models inside the memory Metal can use on a 16 GB Mac; longer meetings are condensed in parts instead.
- `pub const WHISPER_TURBO: KnownModel = KnownModel`: Whisper large-v3-turbo, the optional transcription model (#25). It isn't a summary model, so it's not in `KNOWN_MODELS`; `models::transcription` manages it. `min_runtime` is the whisper.cpp release it was measured with, and `context_limit` doesn't apply.
- `pub fn display_order(id: &str, size_bytes: u64) -> (bool, u64)`: The order the app lists models in: the recommended model first, then smallest first.
- `pub fn context_limit(sha256: &str) -> usize`: The context limit for an installed model: its registry limit when it's a known model, or the app-wide cap for anything imported.
- `pub fn import(`: Copies a GGUF file into `models_dir` and records it. It becomes the summary model only when no other model is installed. Importing a file that's already installed returns the existing record.
- `pub fn remove(id: &str, models_dir: &Path, store: &Store) -> Result<ModelRecord, Remove...`: Deletes an installed model's file and forgets the model. Only a file inside `models_dir` is deleted; a record that points anywhere else is just forgotten.
- `fn is_inside(path: &Path, dir: &Path) -> bool`: Whether `path` resolves to a file under `dir`, following symlinks and `..`.

### `src-tauri/tests/summarize.rs`

- `File overview`: Runs the summary engine against a tiny real model (SmolLM2 135M). It checks plumbing, not summary quality. Requires scripts/fetch-native.sh. Set `EARSHOT_TEST_CPU=1` to run the model on the CPU. CI does, because the virtual GPU on hosted Mac runners makes these tests take minutes instead of seconds.
- `static MODEL_TURN: Mutex<()> = Mutex::new(());`: llama.cpp's CPU threads wait for each other by spinning. Several models running at once on a runner with few cores stall each other, so tests that run the model take turns. Take the turn first, so it's released last.
