# Local AI model: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These notes were once comments in the code. The code has no comments now (see [Ban code comments](20261202-no-code-comments.md)). Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line that the comment sat above, as it read on 2026-12-02. When you change that code, change or remove its note here.

## Decisions

### `src-tauri/src/llm/llama.rs`

- The context of the model is at most 32,768 tokens. That is enough for a meeting of about two hours in one pass. Some models need more memory for each token of context (a large key-value cache). Those models set a lower limit in the list of known models.
  Code: `pub const MAX_CONTEXT: usize = 32_768;`
- This turns off the diagnostic output of llama.cpp and ggml (Metal).
  Code: `llama_cpp_2::send_logs_to_tracing(LogOptions::default().with_logs_enabled(false));`
- Earshot Notes uses the default number of threads of llama.cpp, but never more threads than cores. The threads of llama.cpp wait for each other in a busy loop. So with one thread more than the cores, the model runs about 80 times slower. This happened on CI runners with 3 cores.
  Code: `fn threads() -> i32`
- Everything runs on the CPU. Tests use this on machines with a slow GPU, such as virtual CI runners. The app always uses the GPU.
  Code: `Cpu,`
- These are the settings of Earshot Notes. A low temperature keeps notes true to the transcript. A small penalty for repeats stops small models from saying the same thing again and again.
  Code: `pub const FAITHFUL: Sampling = Sampling`
- These are the settings that Google published for Gemma 4, in its `generation_config.json`.
  Code: `pub const GEMMA_4: Sampling = Sampling`
- Most templates write the BOS token themselves. So Earshot Notes adds it only when it is not there.
  Code: `let add_bos = vocab.should_add_bos() && !prompt.starts_with(&self.tokens.bos);`
- Without these settings, llama.cpp still moves the cache and large operations to the GPU, also when the model must run on the CPU.
  Code: `.with_offload_kqv(on_gpu)`
- The model writes text in pieces called tokens. One character can be split across two tokens. This joins the pieces back into correct UTF-8 text.
  Code: `struct Utf8Stream`
- Bytes that are not valid UTF-8 cannot become valid later. So Earshot Notes replaces them.
  Code: `Err(_) =>`

### `src-tauri/src/llm/resident.rs`

- This sets how long the model stays loaded after a request. A load takes seconds. If the model stays loaded, the next request does not wait for a load. But the model uses memory while it does nothing.
  Code: `pub enum KeepLoaded`
- This returns `model`. If a different model is loaded, Earshot Notes frees that model first, then loads this one. It calls `on_loading` before a load. So two models never use memory at the same time.
  Code: `pub fn get(`

### `src-tauri/src/llm/template.rs`

- This writes the conversation in the format of the model, and adds the start of the reply. Then the model can write its reply. Some templates do not accept a system message. For those, Earshot Notes puts the instructions at the start of the first user message.
  Code: `pub fn render(`

### `src-tauri/src/llm/worker.rs`

- This runs one summary or one chat question at a time, on a background thread. That thread owns the model that summaries and chat share, and reports progress. The model stays loaded between requests for as long as `KeepLoaded` says.
  Code: the whole module, `worker.rs` and `worker/`
- This cancels the summary or answer that runs now, frees the model, and waits up to `timeout` for the thread to confirm. If a model is still loaded when the app closes, the Metal part of ggml stops the process with a crash.
  Code: `pub fn shutdown(&self, timeout: Duration)`
- This summarizes a meeting just after its recording stops, unless it already has a summary (#142). It waits for the request that runs now, if there is one. If the summary cannot start, it reports `SummaryEvent::Failed`. The one exception is when no model is selected.
  Code: `pub fn summarize_stopped(&self, meeting_id: i64)`
- This runs `f` only while no summary or answer is in progress. Until `f` returns, no new one can start. Earshot Notes uses this to change models safely.
  Code: `pub fn when_idle<T>(&self, f: impl FnOnce() -> T) -> Result<T, WorkerError>`

### `src-tauri/src/llm/worker/summary_jobs.rs`

- This gives the summary job for a meeting whose recording stopped. It gives `None` when no summary is needed: the meeting already has a summary, full or partial. It also gives `None` when there is no model. The **Summary** tab of the meeting then explains this, the same as when you click **Summarize**.
  Code: `fn stopped_summary_job(store: &Store, meeting_id: i64) -> Result<Option<SummaryJob>, Wo...`

### `src-tauri/src/llm/worker/run.rs`

- This runs jobs when they come in. When the model does nothing for `idle_limit`, this frees it. It holds the messages to the worker thread, and whether the app is about to close.
  Code: `struct Inbox<'a>`
- Earshot Notes clears the slot before it announces the event. So the window can start the next summary at once.
  Code: `on_summary(event);`

### `src-tauri/src/models/download.rs`

- This downloads a known model. It can continue a download that stopped, it reports progress, and it checks the checksum. This code and the update check (`updates.rs`) are the only code in the app that uses the network. Both run only when you ask.
  Code: the whole file
- If the server sends nothing for 60 seconds, the download fails as a network error. Earshot Notes keeps the part that it got, so a new try continues from there. ureq has no time limit for each read. Its `timeout_recv_body` limits the whole download, which would stop large models on slow connections. So this code finds the stalls itself.
  Code: `const STALL_LIMIT: Duration = Duration::from_secs(60);`
- This downloads `model` to `models_dir/<file name>`, checks its size and checksum, and returns the path of the file. If an earlier try left part of the file, the download continues from there. If you cancel, or the network fails, Earshot Notes keeps the part, so the next try continues. If the finished file fails the check, Earshot Notes deletes it.
  Code: `pub fn fetch_verified(`
- This downloads over HTTPS with ureq. It follows the redirect from Hugging Face to its CDN.
  Code: `pub struct HttpFetch`
- In a test: this test uses the real Hugging Face CDN, so it does not run by default. It downloads only the last kilobyte of the test model that `scripts/fetch-native.sh` gets. To run it:

  ```bash
  cargo test --lib -- --ignored resumes_from_hugging_face
  ```

  Code: `#[test]`

### `src-tauri/src/models/manager.rs`

- This runs `job` for `model` in the background, unless a different download runs. Only one download runs at a time, for any kind of model.
  Code: `pub fn start<T: Send + 'static>(`

### `src-tauri/src/models/mod.rs`

- This is the version of llama-cpp-2 that this build runs. The list of models records it as the lowest runtime that each known model works with. It must be the exact version that `Cargo.toml` pins.
  Code: `pub const RUNTIME_VERSION: &str = "0.1.161";`
- This is the largest context, in tokens, that the model runs with. It keeps the key-value cache of larger models inside the memory that Metal can use on a Mac with 16 GB. Longer meetings are condensed in parts instead.
  Code: `pub context_limit: usize,`
- This is Whisper large-v3-turbo, the optional transcription model (#25). It is not a summary model, so it is not in `KNOWN_MODELS`. `models::transcription` manages it. Its `min_runtime` is the whisper.cpp release that it was measured with. `context_limit` does not apply to it.
  Code: `pub const WHISPER_TURBO: KnownModel = KnownModel`
- The app lists the recommended model first. Then it lists the others from smallest to largest.
  Code: `pub fn display_order(id: &str, size_bytes: u64) -> (bool, u64)`
- This gives the context limit for an installed model. For a known model, it is the limit in the list. For an imported model, it is the limit for the whole app.
  Code: `pub fn context_limit(sha256: &str) -> usize`
- This copies a GGUF file into `models_dir` and records it. It becomes the summary model only when no other model is installed. If the file is already installed, this returns the record that is there.
  Code: `pub fn import(`
- This deletes the file of an installed model, and forgets the model. Earshot Notes deletes only a file inside `models_dir`. If the record points to a file anywhere else, Earshot Notes only forgets the record.
  Code: `pub fn remove(id: &str, models_dir: &Path, store: &Store) -> Result<ModelRecord, Remove...`
- This tells if `path` is a file under `dir`. It follows symlinks and `..` to find out.
  Code: `fn is_inside(path: &Path, dir: &Path) -> bool`

### `src-tauri/tests/summarize.rs`

- In a test: these tests run the summary engine with a tiny real model (SmolLM2 135M). They check that the parts connect, not how good the summaries are. Run `scripts/fetch-native.sh` first. Set `EARSHOT_TEST_CPU=1` to run the model on the CPU. CI does this, because the virtual GPU on hosted Mac runners makes these tests take minutes, not seconds.
  Code: the whole file
- In a test: the CPU threads of llama.cpp wait for each other in a busy loop. On a runner with few cores, many models at the same time make each other so slow that they almost stop. So tests that run the model take turns. A test takes its turn first, so it gives the turn back last.
  Code: `static MODEL_TURN: Mutex<()> = Mutex::new(());`
