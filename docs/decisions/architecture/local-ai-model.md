# Local AI model

## Notes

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

### `src-tauri/src/llm/llama/utf8_stream.rs`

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
  Code: `fn stopped_summary_job(`

### `src-tauri/src/llm/worker/run.rs`

- This runs jobs when they come in. When the model does nothing for `idle_limit`, this frees it. It holds the messages to the worker thread, and whether the app is about to close.
  Code: `struct WorkerThread<'a>`
- Earshot Notes clears the slot before it announces the event. So the window can start the next summary at once.
  Code: `(self.on_summary)(event);`

### `src-tauri/src/models/download.rs`

- This downloads a known model. It can continue a download that stopped, it reports progress, and it checks the checksum. This code and the update check (`updates.rs`) are the only code in the app that uses the network. Both run only when you ask.
  Code: the whole file
- If the server sends nothing for 60 seconds, the download fails as a network error. Earshot Notes keeps the part that it got, so a new try continues from there. ureq has no time limit for each read. Its `timeout_recv_body` limits the whole download, which would stop large models on slow connections. So this code finds the stalls itself.
  Code: `const STALL_LIMIT: Duration = Duration::from_secs(60);`
- This downloads `model` to `models_dir/<file name>`, checks its size and checksum, and returns the path of the file. If an earlier try left part of the file, the download continues from there. If you cancel, or the network fails, Earshot Notes keeps the part, so the next try continues. If the finished file fails the check, Earshot Notes deletes it.
  Code: `pub fn fetch_verified(`
- Whisper and the voice model use `fetch_verified`, because the app finds them by their file names. A local AI model has a record in the database, so `download` can give its file another name.
  Code: `file_place::for_download(model, models_dir, store)?`
- This downloads over HTTPS with ureq. It follows the redirect from Hugging Face to its CDN.
  Code: `pub struct HttpFetch`

### `src-tauri/src/models/download/tests.rs`

- In a test: this test uses the real Hugging Face CDN, so it does not run by default. It downloads only the last kilobyte of the test model that `scripts/fetch-native.sh` gets. To run it:

  ```bash
  cargo test --lib -- --ignored resumes_from_hugging_face
  ```

  Code: `#[test]`

### `src-tauri/src/models/manager.rs`

- This runs `job` for `model` in the background, unless a different download runs. Only one download runs at a time, for any kind of model.
  Code: `pub fn start<T: Send + 'static>(`
- The check of found model files uses the same place as a download. So a download can't replace a file while the app checks it. See [When to check model files that have no record](local-ai-model.md#when-to-check-model-files-that-have-no-record).
  Code: `pub struct Downloads`

### `src-tauri/src/models/mod.rs`

- This is the version of llama-cpp-2 that this build runs. The list of models records it as the lowest runtime that each known model works with. It must be the exact version that `Cargo.toml` pins.
  Code: `pub const RUNTIME_VERSION: &str = "0.1.161";`
- This is the largest context, in tokens, that the model runs with. It keeps the key-value cache of larger models inside the memory that Metal can use on a Mac with 16 GB. Longer meetings are condensed in parts instead.
  Code: `pub context_limit: usize,`
- This is Whisper large-v3-turbo, the optional transcription model (#25). It is not a summary model, so it is not in `KNOWN_MODELS`. `models::transcription` manages it. Its `min_runtime` is the whisper.cpp release that it was measured with. `context_limit` does not apply to it.
  Code: `pub const WHISPER_TURBO: KnownModel = KnownModel`
- The app lists the recommended model first. Then it lists the others from smallest to largest.
  Code: `pub fn display_order(id: &str, size_bytes: u64) -> (bool, u64)`
- This gives the context limit for an installed model. For a known model, it is the limit in the list and the file is not read. For any other checksum, it reads the GGUF header of the file and measures a safe limit from it.
  Code: `pub fn resolve_context_limit(path: &Path, sha256: &str) -> Result<usize, GenerateError>`
- This deletes the file of an installed model, and forgets the model. Earshot Notes deletes only a file inside `models_dir`. If the record points to a file anywhere else, Earshot Notes only forgets the record. A download or an import of the same model can finish at the same moment. So this holds the lock for saved files until both the file and the record are gone (#432).
  Code: `pub fn remove(id: &str, models_dir: &Path, store: &Store) -> Result<ModelRecord, Remove...`
- This tells if `path` is a file under `dir`. It follows symlinks and `..` to find out.
  Code: `fn is_inside(path: &Path, dir: &Path) -> bool`

### `src-tauri/src/models/import.rs`

- This copies a GGUF file into `models_dir` and records it. It becomes the summary model only when no other model is installed. If the file is already installed, this returns the record that is there. If it is a new file for a known model that is installed, it replaces the old file (#421).
  Code: `pub fn import(`
- An import first checks that the app can use the model, because the checksum of a large file takes seconds or minutes (#438). A known model has its own context limit, so this check must never refuse one. But only the checksum shows that a file is a known model. So a file that fails the check, but has the exact size of a known model, gets its checksum first. If it is not a known model, the import refuses it then.
  Code: `fn checksum_of_usable_model(`
- This copies the file and saves the record. The import calls it only while it holds the import lock.
  Code: `fn copy_and_save(`
- This names the unfinished copy. The import copies to this file first, and then renames it. A running job can still have the old file open. A rename lets that job finish with the old contents. A copy over the old file would change the contents while the job reads them.
  Code: `fn copying_path(id: &str, models_dir: &Path) -> PathBuf`
- The first import may work for minutes. A plain lock would make a second import sleep with no way to stop it. So a waiting import asks for its turn every 200 ms, and looks for a cancel each time (#439).
  Code: `fn wait_for_a_turn(`
- On one disk, macOS can usually clone a file almost at once, because both files share the same blocks until one changes. That copy can't report progress. So the import copies in parts only between two disks.
  Code: `if !on_one_disk(source, copying.parent().unwrap_or(copying))? {`

### `src-tauri/src/models/import/watch.rs`

- This tells the window about the current step, and tells the import about a cancel. It looks for a cancel after each part of 1 MiB. It reports only when the whole percent changes, so a step sends at most 101 events.
  Code: `pub fn after_each_part(`

### `src-tauri/src/models/imports.rs`

- This keeps a cancel switch for each running import, by the ID that the window chose. The entry goes away when the import ends. So a late cancel does nothing, and it never stops another import.
  Code: `pub struct Imports {`

### `src-tauri/src/models/usable.rs`

- This tells how much context a model that is not in the list can use, or why the app can't use it. The import and the load both call it, so they always agree. The messages are in plain words, and the exact reason goes to the log.
  Code: `pub fn measured_context_limit(path: &Path) -> Result<usize, UnusableModel>`
- The message shows the budget as 10.7 GB, because the window shows sizes in units of 1,000,000,000 bytes. It is the same 10 GiB.
  Code: `fn gigabytes(bytes: u64) -> String`
- A damaged file can hold any text in its header, and the reason can repeat it. So the log gets one line of at most 200 characters.
  Code: `fn logged_reason(error: &GgufError) -> String`

### `src-tauri/src/models/file_place.rs`

- This picks the path for the file of a model. When a release pins a new file for a known model, the ID stays the same. Then the new file takes the path of the old one, and the app keeps one file for that model (#421).
  Code: `fn installed_file(`
- Only one import copies a file at a time. A second import of the same file waits, then finds the installed model and uses it (#433). Without this lock, both would write to one unfinished copy. It is not the lock below, because a copy of several gigabytes would then block a removal. Code that needs both locks takes this one first.
  Code: `pub fn try_import_alone() -> Option<MutexGuard<'static, ()>>`
- An import can run while a download finishes. This lock lets only one of them choose a name, rename its file, and save the record. Without it, both could choose the same free name. A removal and the check of found files take it too. A copy, a download, or a checksum is slow, so it finishes before the lock.
  Code: `pub fn save_alone() -> MutexGuard<'static, ()>`
- A download uses the normal file name, so the app can find the file again after it makes a new database. It overwrites a leftover file that no record uses. It takes a name with a number only when another installed model has the normal name (#420). This is true even when the file of that model is missing, so two records never point to one file. A new database does not find a file that has a name with a number. You then download that model again.
  Code: `pub fn for_download(`
- The usual macOS file system ignores case in file names. So `Model.gguf` and `model.gguf` are one file.
  Code: `fn same_file_name(a: &Path, b: &Path) -> bool`

### `src-tauri/src/models/unfinished_copies.rs`

- When you quit the app during an import, the unfinished copy stays in the models folder (#436). It can be several gigabytes. So the app deletes unfinished copies each time it opens the database. The window can't start an import before that, so the cleanup never deletes the copy of a running import in the same app. A second copy of the app on the same data folder isn't supported.
  Code: `pub fn delete_all(models_dir: &Path, store: &Store) -> Result<(), CleanupError>`
- The cleanup leaves a file that an installed model uses, even if its name ends in `.copying`. It also leaves `.part` files, because a download can continue from them. Version 0.6.1 and older copied straight to the final file name. The cleanup can't tell such a file from one that you put there, so it leaves it.
  Code: `let is_installed = models`

### `src-tauri/src/models/found_file.rs`

- A file needs a check only when its name and size are right and no record has its model, its checksum, or its file name. The app asks this again after the checksum, because an import can install the model in that time.
  Code: `pub fn needs_check(`
- This lists a file only when its checksum is right.
  Code: `pub fn check(`
- This lists a file after the caller checked its contents. An import of a known model calls it too. If the models folder already has the same file with no record, the import lists that file and makes no second copy. The import computes the checksum itself, so that it can show progress and stop. The window then shows **Checking the file** two times: for your file, and for the file in the folder.
  Code: `pub fn list(`

### `src-tauri/src/models/gguf.rs`

- This reads only the metadata header of a GGUF file, up to 64 MiB. It records each non-tokenizer entry's offset and skips its value without building it, then decodes only the fields the estimator needs, so shape entries after the tokenizer still count and unrelated values never use memory. Array nesting is capped, and the per-layer key-value array is capped at the block count. Dimensions above generous maxima are rejected, and a scalar key-value head count is multiplied once instead of looping per layer.
  Code: `pub fn read_header(path: &Path) -> Result<AttentionShape, GgufError>`

### `src-tauri/src/models/gguf/memory.rs`

- This is the memory budget for a model that is not in the list of known models. The estimate is the file size plus the key-value cache at 16-bit precision for every layer, as if every layer used full attention. So it is an upper limit: models with linear attention or sliding windows use less.
  Code: `pub const UNKNOWN_MODEL_MEMORY_BUDGET_BYTES: u64 = 10 * 1024 * 1024 * 1024;`
- This reserves part of that budget for the runtime's compute buffers, which the file-plus-cache estimate does not count. Measured peaks for full-attention models run a few hundred megabytes over the estimate.
  Code: `pub const UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES: u64 = 512 * 1024 * 1024;`
- This gives the limit for a model that is not in the list: the smallest of its native window, `MAX_CONTEXT`, and the largest context that fits the file plus the key-value cache in the budget after the reserve, rounded down to a multiple of 256 tokens, the alignment llama.cpp applies. A file at or over the budget, or an allowance below 4096 tokens, fails instead of loading. A native window below 4096 tokens fails with its own error, because more memory would not help.
  Code: `pub fn unknown_context_limit(`

### `src-tauri/src/vault/found_models.rs`

- This looks in the models folder for files of known models that have no record, and checks them one at a time. When a download runs, it stops, and the next start of the app checks the rest.
  Code: `pub fn list_found(`
- When the contents are wrong, the window gets the event of a cancelled download. That event shows the **Download** button again, with no error, because you did not start anything that failed. The file stays until a download replaces it.
  Code: `DownloadEvent::Done(None) => DownloadEvent::Failed {`

### `src/features/models/modelDownloads.tsx`

- This keeps the state of an import, like the state of a download. So the button still shows a running import after you leave a panel and return (#433).
  Code: `const importFile = useCallback(async () => {`
- A progress event can arrive after its import ended. The core can also still run an import from before the window reloaded. So the window uses only the events that have the ID of its own running import (#439). The ID is the time of the click.
  Code: `if (importId === runningImport.current) setImportStep(step);`
- An error clears when you leave the last panel, but only if you saw it. A meeting keeps its **Summary** and **Chat** tabs in the page while they are hidden. Without this rule, an error that arrived there would clear before you saw it.
  Code: `const markErrorsSeen = useCallback(() => {`
- In a development build, React's `StrictMode` removes each new panel and adds it again at once. This is not a move to another panel, so the errors stay.
  Code: `const remounted = views.has(viewId);`

### `src-tauri/tests/summarize.rs`

- In a test: these tests run the summary engine with a tiny real model (SmolLM2 135M). They check that the parts connect, not how good the summaries are. Run `scripts/fetch-native.sh` first. Set `EARSHOT_TEST_CPU=1` to run the model on the CPU. CI does this, because the virtual GPU on hosted Mac runners makes these tests take minutes, not seconds.
  Code: the whole file
- In a test: the CPU threads of llama.cpp wait for each other in a busy loop. On a runner with few cores, many models at the same time make each other so slow that they almost stop. So tests that run the model take turns. A test takes its turn first, so it gives the turn back last.
  Code: `static MODEL_TURN: Mutex<()> = Mutex::new(());`

## Decisions

### Runtime for the local AI model

#### Context

Summaries must run on your Mac, with no network connection. Needle comes with Whistle, but it is a model that calls tools. It cannot write a summary of a meeting. So the app needs a second way to run an AI model. That way must:

- use the graphics chip (GPU) on macOS, so it is fast.
- have a path to Windows and Linux.

#### Decision

Build llama.cpp into the Rust core, through the `llama-cpp-2` crate. On macOS it uses the GPU through Metal. On Windows and Linux it uses CUDA or Vulkan. A model is one GGUF file. You get a model in one of two ways:

- You import a file that is already on your Mac.
- You start a download yourself, one time.

#### Alternatives considered

- **Ollama:** This needs the least code. But you must install a separate app and keep it running.
- **The Cactus engine:** It comes from the same company as Whistle, and it runs Gemma, Qwen, and LFM. But it does not say yet how it works on Windows and Linux desktops.

#### Consequences

- The app needs no other program to run a model. The model runs inside the app.
- The recommended model was Gemma 4 E2B (`gemma-4-E2B-it-Q4_K_M.gguf`, 3.1 GB, Apache 2.0). `src-tauri/src/models/mod.rs` pins it by its Hugging Face revision and its SHA-256. [Recommended local AI model](local-ai-model.md#recommended-local-ai-model) replaces it with Qwen3.5 4B, and changes the list of other models.
- The app also offered other models that fit on a Mac with 16 GB. All were Q4_K_M files, under Apache 2.0 or MIT: Qwen3 4B Instruct 2507, Phi-4 mini, Gemma 4 E4B, Qwen3 8B, Ministral 3 8B, and Ministral 3 14B.
  - Each model has a context limit in the registry. The limit keeps its key-value cache inside the memory that Metal can use. The 8B models have 16K tokens. The 14B model has 8K.
  - When a meeting is too long for the limit, the app condenses it in parts.
- Each model has its own chat template, written in Jinja. The app makes each prompt from that template, with `minijinja` and `minijinja-contrib`. Two other ways fail:
  - The template engine in llama.cpp does not know the format of Gemma 4.
  - A format written by hand breaks for models that you import.
- At first, the model loaded for each summary and unloaded when the summary was done. So it did not hold about 3 GB of memory while you were in a call. But each summary waited a few seconds for the model to load. Since #117, the model stays loaded for five minutes after the last summary or question. **Settings** also offers **Never**, **15 minutes**, and **Always**.
- A summary shows in the window while the model writes it. A small Markdown renderer shows the text. It makes React elements, and never adds HTML. So text in a transcript cannot add markup to the page.
- The model is too large to put in the app (2.7 GB for Qwen3.5 4B at Q4). So the setup at first launch includes a step to get a model.
- A long meeting can be too large for the context window of the model. Then the app summarizes it with map-reduce: it summarizes each window of the transcript, then combines those summaries.

### Recommended local AI model

#### Context

[Runtime for the local AI model](local-ai-model.md#runtime-for-the-local-ai-model) made Gemma 4 E2B the recommended model, because it was small and fast. But the benchmark of October 8 showed a problem. As meetings got longer, it lost more of the specifics. In one meeting of two hours, it kept none. [#96](https://github.com/tapresle/Earshot-Notes/issues/96) asked two questions: should it stay the recommended model, and should the list of models change?

The recommended model must:

- fit the budget of 10 GB on a Mac with 16 GB.
- keep the specifics in long meetings.
- start to write soon.
- answer questions in chat.
- have the Apache 2.0 or MIT license.

#### Decision

Recommend Qwen3.5 4B (`Qwen3.5-4B-Q4_K_M.gguf`, 2.7 GB, Apache 2.0). Offer four models in all:

- **Qwen3.5 4B,** recommended.
- **Gemma 4 E4B,** from its QAT file (`gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf`), not from Q4_K_M.
- **Ministral 3 8B,** with no change.
- **Qwen3.5 9B,** new.

Remove Gemma 4 E2B, Phi-4 mini, Qwen3 4B Instruct, Qwen3 8B, and Ministral 3 14B.

#### Evidence

From [`docs/benchmarks/20261011-summary-models.md`](../../benchmarks/20261011-summary-models.md):

- Qwen3.5 4B kept 73 of 75 specifics. That ties for the most. Gemma 4 E2B kept 59.
- In a meeting of two hours, it used at most 3.8 GB of memory, the same as Gemma 4 E2B. Its cache grows 34 MB for each 1K tokens. The cache of Qwen3 4B Instruct grows 147 MB.
- For a meeting of two hours, it started to write the notes in 28 seconds on average. No other model started sooner.
- It writes as fast as the other small models, at 111 tokens per second.
- Qwen3.5 9B kept as many specifics, with no mistakes, in 6.6 GB.

#### Alternatives considered

- **Keep Gemma 4 E2B, or move to its QAT file:** The QAT file uses less memory. But both keep only 59 or 60 specifics.
- **Ministral 3 8B as the recommended model:** It keeps as many specifics. But it needs 7.1 GB and a 16K context, and it takes twice as long to start to write.
- **Qwen3.5 9B as the recommended model:** It writes the most accurate notes. But it is a download of 5.7 GB, and it uses 6.6 GB of memory. It stays on the list for people who want it.
- **Granite 4.1:** The 3B model kept the fewest specifics in long meetings. The 8B model is over the budget.
- **Gemma 4 12B QAT:** Its cache grows 341 MB for each 1K tokens. So in a meeting of two hours it gets to 17.1 GB.

#### Consequences

- Qwen3.5 is a thinking model: it can write its reasoning before its answer. The app makes its chat template with thinking turned off, as it did before for Qwen3. So the notes have no text of its reasoning.
- Every model on the list now runs at the context limit of 32K, except Ministral 3 8B. It stays at 16K.
- If you downloaded a model that the list removed, you keep it as an installed model. But it has no entry in the registry now. So the app does not use its old limit. When the model loads, the app reads its file and calculates how much context fits in a memory budget of 10 GiB, 32K at most. For Ministral 3 14B, that is 11,776 tokens.
- The README and the website list the new models.

### When to check model files that have no record

#### Context

A new database has no records of models. This happens, for example, after **Continue without my meetings**. The files of the models can still be in the models folder. The app lists them again, so you don't download several gigabytes a second time.

At first, the app compared only the name and the size of each file. So it could list a file with other contents as the known model (#434). A checksum finds this. But a checksum reads the whole file, and that takes seconds for each model.

#### Decision

Check the files in the background, just after the database opens, at every start of the app. The model and the setup checklist show **Verifying the download…** during the check. The app lists a file only when its checksum is right.

#### Alternatives considered

- **Check while the database opens.** The window would wait. `shasum` took about 5 seconds for the recommended model on an M5 Max, so all four models could take about 35 seconds.
- **Check only after the app makes a new database.** If you quit during the check, the app would never list the other files.
- **Do not list the files.** You would download each model again.

#### Consequences

- Until the check of a file ends, its model is not installed. So you can't summarize or chat in the first seconds after the app makes a new database.
- No model can download while the check runs.
- A start with nothing to check reads only the names and sizes of files.
- A file with wrong contents gets a new check at each start, until a download replaces it.

### How an import shows progress and stops

#### Context

An import reads the whole file for its checksum. That takes minutes for a large file on a slow disk. The button showed only one text that never changed, and you could not stop the import (#439).

#### Decision

Each import has its own ID. The core sends the step of the import and the bytes done with that ID. **Cancel import** names the ID, and works in every step. A cancel is not an error: it deletes the unfinished copy, saves no record, and shows no message.

A copy on one disk stays a single fast copy. Only a copy between two disks goes in parts and shows progress.

#### Alternatives considered

- **One cancel switch for all imports.** An import can continue in the core after the window reloads, and a second import then waits for it. One switch would stop both.
- **Always copy in parts.** Every import could show the progress of its copy. But a copy on one disk would then write several gigabytes that macOS can share.
- **Use the download manager.** It runs one job at a time and refuses the next one. An import waits for its turn instead, and it can run during a download.

#### Consequences

- The window can ignore the late events of an import that ended.
- A copy on one disk shows 0% until it ends. A cancel in that time works only after the copy ends.

## Changes

- 2026-10-03: Added "Runtime for the local AI model".
- 2026-10-11: Added "Recommended local AI model".
- 2026-12-16: Merged from `20261202-local-ai-model-notes.md`, `20261003-embedded-llama-cpp.md`, `20261011-recommended-summary-model.md`.
- 2026-12-27: Added "When to check model files that have no record".
- 2026-12-27: Added "How an import shows progress and stops".
