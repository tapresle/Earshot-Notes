# Local AI model

[Architecture overview](README.md)

The local AI model writes summaries, and answers your questions about a meeting. One thread, `model-worker`, owns the model. It runs one job at a time: a summary or a chat question. Both run llama.cpp on the GPU through `llama-cpp-2`.

## Components

```mermaid
flowchart TB
    subgraph ui["Window"]
        summaryTab["Summary tab<br/>useSummary"]
        chatTab["Chat tab<br/>useChat"]
    end

    subgraph cmds["Commands (blocking pool)"]
        summarizeCmd["summarize_meeting<br/>is_final = not recording this meeting"]
        askCmd["ask_meeting"]
        cancelCmds["cancel_summary, cancel_chat,<br/>active_summary, active_chat"]
        settingsCmds["select_model, remove_model,<br/>set_keep_model_loaded"]
    end

    subgraph worker["llm::worker::ModelWorker"]
        api["summarize / ask<br/>refuse if busy (WorkerError::Busy),<br/>read the selected model and a<br/>snapshot of the meeting, then queue"]
        active["Active slot<br/>meeting, Work::Summary or Work::Chat,<br/>cancel flag"]
        thread["model-worker thread<br/>run_worker loop"]
        resident["llm::resident::Resident<br/>one loaded model, keyed by id + SHA-256"]
        api --> active
        api -- "Message::Summary / Message::Chat" --> thread
        thread --> resident
    end

    subgraph jobs["Jobs"]
        sjob["summarize::job::run<br/>summarize, save, name an untitled meeting"]
        cjob["chat::job::run<br/>answer, save the exchange"]
    end

    llama["llm::llama::LlamaGenerator<br/>implements llm::generator::Generator"]
    template["llm::template<br/>the model's own Jinja chat template,<br/>rendered with minijinja,<br/>enable_thinking = false"]
    store[("Store<br/>summaries, chat_messages,<br/>meetings.title")]

    summaryTab --> summarizeCmd --> api
    chatTab --> askCmd --> api
    cancelCmds --> active
    settingsCmds -- "unload, keep_loaded,<br/>when_idle" --> worker
    thread --> sjob
    thread --> cjob
    sjob --> llama
    cjob --> llama
    llama --> template
    sjob --> store
    cjob --> store
    thread -- "summary:progress, summary:text,<br/>summary:done, summary:failed<br/>chat:progress, chat:text,<br/>chat:done, chat:failed" --> ui
```

- **One job at a time.** If you ask for a summary while a question runs, or the reverse, the app refuses. The message tells you what runs now.
- **A summary when a recording stops (#142).** Turn on **Summarize a meeting when I stop recording** (`summarize_on_stop` in `settings`). Then the app summarizes the meeting after you stop.
  - `commands::recording::stop` asks the transcription worker to run `group_then_summarize`. The worker does this after the last pieces of speech are turned into text and saved (`TranscriptionWorker::after_queued`). That groups the meeting by voice first, when **Group speakers by voice** is on (see [Recording and transcription](recording-and-transcription.md#grouping-by-voice)). Then it calls `ModelWorker::summarize_stopped`, also when the grouping fails.
  - That call puts a `SummarizeStopped` message in the queue. The app does not refuse it. So it waits until a question that runs now is done.
  - When the thread gets to it, the app skips a meeting that has any summary, full or partial. It also skips a meeting when no model is selected. Any other reason to stop, such as nothing to summarize, shows as `summary:failed` in the **Summary** tab.
  - If you ask for something while it waits, your request goes first.
  - A quit skips it. `ModelWorker::shutdown` sets `closing` before the thread gets to it. Also, a quit stops the recording without `commands::recording::stop`.
- **A copy of the meeting, not live reads.** `summarize` and `ask` read the notes, the transcript, the vocabulary terms, and the chat history of the meeting first. They pass these in the job. So a job sees the meeting as it was when you asked.
- **The `Generator` trait** keeps the logic of summaries and chat apart from llama.cpp. So their tests can use a fake model.

## Model lifecycle

The model loads when a job needs it. It stays loaded for the time that you set. Then the app frees its memory, unless you chose **Always**.

```mermaid
stateDiagram-v2
    [*] --> Unloaded
    Unloaded --> Loading: a job arrives (stage Loading)
    Loading --> Loaded: LlamaGenerator loads the file
    Loading --> Unloaded: load fails (job fails)
    Loaded --> Loaded: job for the same model
    Loaded --> Loading: job for a different model (old one freed first)
    Loaded --> Unloaded: idle for keep_model_loaded<br/>(Never = at once, 5 min default, 15 min)
    Loaded --> Unloaded: select_model or remove_model
    Loaded --> Unloaded: shutdown (quitting)
    Unloaded --> [*]: shutdown
```

- **Unload when idle.** While a model is loaded, the thread waits for its queue with `recv_timeout`, set to the idle limit. When the time runs out, the app frees the model. **Always** waits with no limit.
- **To delete a meeting,** the app deletes it first. Then `ModelWorker::cancel_meeting` cancels the job that runs, but only if the job is for that meeting.
- **To remove a model,** the app runs the removal inside `when_idle`. That waits until the active slot is clear. So a job that runs never loses its model.
- **A quit** sets the cancel flag of the job that runs, and sends `Shutdown`. Then it waits up to 3 seconds for the model to be freed. If a model is still loaded when the app closes, the Metal part of ggml crashes the app.

## Context and memory

The context is how much text the model can read and write in one job. A longer context uses more memory.

`LlamaGenerator` limits the context of the model to the smallest of three values:

- the length that the model was trained on
- `llm::llama::MAX_CONTEXT` (32,768 tokens)
- the `context_limit` of the model in the list of known models. Some models need memory that grows fast with the context (the key-value cache), and they set a lower limit.
- for a model that is not in the list, such as an imported model or a model removed from the list, the smallest of its native window, `MAX_CONTEXT`, and the largest context that fits the file plus an estimate of the key-value cache in a 10 GiB budget, after reserving 512 MiB for runtime buffers and rounding down to a multiple of 256 tokens. The estimate reads the GGUF header before loading, and assumes full attention at 16-bit precision in every layer, so it is an upper limit. If the header cannot be read, or the budget allows fewer than 4096 tokens, the load fails instead of using 32K.

Each call to `generate` makes a new llama.cpp context. Its size is the prompt plus the room for the output. So short meetings use less memory than long meetings.

The table below gives the resolved limit for each GGUF file in `src-tauri/tests/models/`, computed from its header with that estimate and treated as unlisted, after reserving 512 MiB of the budget for runtime buffers and rounding down to a multiple of 256 tokens, the alignment llama.cpp applies. These are estimates of the file plus cache total, not measured peak memory. The two rows well below 32,768 show why an imported or retired model needs the measurement: Ministral 3 14B would use more than the budget at 32K, and Gemma 4 12B uses far more per token.

| File | Native window | File size (GiB) | KV cache (MB / 1K tokens) | Resolved limit |
| --- | ---: | ---: | ---: | ---: |
| Ministral-3-14B-Instruct-2512-Q4_K_M.gguf | 262,144 | 7.67 | 160 | 11,776 |
| Ministral-3-8B-Instruct-2512-Q4_K_M.gguf | 262,144 | 4.84 | 136 | 32,768 |
| Phi-4-mini-instruct-Q4_K_M.gguf | 131,072 | 2.32 | 128 | 32,768 |
| Qwen3-4B-Instruct-2507-Q4_K_M.gguf | 262,144 | 2.33 | 144 | 32,768 |
| Qwen3-8B-Q4_K_M.gguf | 40,960 | 4.68 | 144 | 32,768 |
| Qwen3.5-4B-Q4_K_M.gguf | 262,144 | 2.55 | 128 | 32,768 |
| Qwen3.5-9B-Q4_K_M.gguf | 262,144 | 5.29 | 128 | 32,768 |
| gemma-4-12B-it-qat-UD-Q4_K_XL.gguf | 262,144 | 6.26 | 656 | 5,120 |
| gemma-4-E2B-it-Q4_K_M.gguf | 131,072 | 2.89 | 70 | 32,768 |
| gemma-4-E2B-it-qat-UD-Q4_K_XL.gguf | 131,072 | 2.44 | 70 | 32,768 |
| gemma-4-E4B-it-Q4_K_M.gguf | 131,072 | 4.64 | 168 | 30,208 |
| gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf | 131,072 | 3.93 | 168 | 32,768 |
| granite-4.1-3b-Q4_K_M.gguf | 131,072 | 1.96 | 80 | 32,768 |
| granite-4.1-8b-Q4_K_M.gguf | 131,072 | 4.98 | 160 | 29,440 |
| smollm2-135m-instruct-q4_k_m.gguf | 8,192 | 0.10 | 22 | 8,192 |

| Output room | Size |
|---|---|
| Finished notes (`summarize::run::summary_tokens`) | a quarter of the context, at most 4,096 tokens |
| Each condensed part (`part_tokens`) | an eighth of the context, at most 1,024 tokens |
| A chat answer (`chat::answer::answer_tokens`) | a quarter of the context, at most 1,024 tokens |
| Earlier questions and answers sent with a question | an eighth of the context |

## Summaries

When the whole meeting fits in the context, the model writes the notes in one pass. When it does not fit, the app first condenses the transcript in parts. Then the model writes the notes from the parts.

```mermaid
flowchart TB
    start["summarize::job::run"]
    load["Resident::get<br/>(Stage::Loading if a load is needed)"]
    single["summary_messages:<br/>instructions + reading rules,<br/>title, notes as the outline,<br/>vocabulary terms, every transcript line"]
    fits{"Prompt + notes room<br/>fit the context?"}
    write["generate the notes<br/>(Stage::Writing, streams summary:text)"]
    windows["prompt::windows: split the lines<br/>into parts that fit"]
    parts["part_messages per part<br/>(Stage::Reading part i of n):<br/>specifics first, routine updates last,<br/>the notes mark what matters"]
    combined["combine_messages:<br/>instructions + reading rules,<br/>title, notes, the condensed parts,<br/>marked lines word for word if they fit"]
    fits2{"Combined prompt fits?"}
    again["Condense the parts again"]
    tooSmall["GenerateError::ContextTooSmall<br/>when condensing can't shrink further"]
    me["label: remove [IMPORTANT],<br/>note_taker: rewrite 'Me' as 'you'<br/>in streamed and final text"]
    save["Store::insert_summary<br/>(upto_ms, is_final, model id)"]
    title["name_untitled: if the title is still<br/>'Untitled meeting', suggest one<br/>from the summary and save it<br/>only if still untitled"]
    done["summary:done (summary, title)"]

    start --> load --> single --> fits
    fits -- "yes" --> write
    fits -- "no" --> windows --> parts --> combined --> fits2
    fits2 -- "yes" --> write
    fits2 -- "no" --> again --> windows
    windows -. "no progress" .-> tooSmall
    write --> me --> save --> title --> done
```

The passes that write the notes, `summary_messages` and `combine_messages`, send the instructions in use, followed by `prompt::READING_RULES`.

- The instructions are `prompt::DEFAULT_INSTRUCTIONS`, unless you replace them in **Settings** > **Summaries** (`summarize::instructions`, at most 6,000 characters).
- The reading rules always come after the instructions. They say, for example, who "Me" is, and that the model must never invent facts. So your own instructions cannot change how the model reads the meeting data.
- The prompts to condense and to make a title never change.
- The app stores only your own text. So when you have none, summaries follow the default of the version that runs.
- A summary copies the instructions when it goes into the queue.

A meeting can have marked moments (#395). `summarize::marked` then does two things. It adds a rule after the reading rules: cover what the marked lines say, under their normal topic. It also gives the model the lines that the transcript shows in bold, with the label `[IMPORTANT]`.

- In one pass, the label goes in front of each marked line of the transcript. When only the labels and the rule do not fit, the prompt goes without them, so a mark never makes a meeting condense.
- In a condensed meeting, the parts do not change. The final pass also gets the marked lines, word for word. They use the space that is left, and at most a quarter of the context. The lines nearest to a click go first.
- A meeting with no marked lines gets the same prompt as before. Chat never gets the label.

The notes come from one pass over the transcript or its condensed parts. A first pass that pulls out facts, or that plans the notes, was measured two times, and it made the notes worse. [Number of passes for a summary](../decisions/features/summaries.md#number-of-passes-for-a-summary) has the numbers.

### Editing a summary

You can correct the newest summary in the **Summary** tab (#394). Each change adds a row to `summaries`, and the newest row is the summary that the app shows, copies, exports, and searches.

- **Edit** saves your text with `edit_summary`. The new row has `edited` set to 1.
- **Restore previous version** adds a copy of the version before with `restore_previous_summary`. So a second restore undoes the first. It shows only when the newest summary or the one before it is edited.
- **Summarize** asks first when the newest summary or the one before it is edited. The model never reads your edits, and you can go back only one step.
- The app refuses an edit or a restore while a summary of that meeting is written (`ModelWorker::unless_summarizing`).
- A summary is partial when it was made during the recording, or when a transcript line ends after `upto_ms`.
- `SummaryDraftsProvider` in the window keeps an edit that you did not save, until you quit the app.

## Chat

A clear question about the beginning, middle, or end of the meeting, such as "What did we decide at the start?", uses transcript near that point. It does not need a topic or a previous question. The window is a quarter of the transcript's elapsed time, with a minimum of one minute and a maximum of ten minutes. A question about your notes never uses the window. A comparison of two times, or a topic near a time word, such as "the button in the middle", does not use it at first. For these and all other questions, when the whole meeting fits in the context, the model reads all of it. Otherwise, the app picks the parts that best match your question. When nothing matches and the question mentions a period, the app uses the transcript near that point. Questions such as "What topics did I list?" look for notes even without the word "notes". A follow-up whose meaningful words are only ask or explain, such as "What is he asking them?", can search using the previous question. Each selected part has a label, and the answer cites the labels.

```mermaid
flowchart TB
    start["chat::job::run"]
    load["Resident::get, then Stage::Writing"]
    history["recent_turns: the latest questions<br/>and answers that fit an eighth<br/>of the context, without citations"]
    label["Label every source in scope:<br/>transcript in the requested time window;<br/>otherwise transcript and notes"]
    fitsAll{"All in-scope sources fit?"}
    retrieve["Timeframe question: keep the closest<br/>lines that fit; otherwise<br/>chat::retrieve::select scores matches<br/>and keeps the best within budget,<br/>or uses a mentioned period<br/>when nothing matches"]
    empty{"Anything selected?"}
    notCovered["NOT_COVERED, without<br/>calling the model"]
    prompt["chat::prompt::messages<br/>sources are data, cite labels<br/>in brackets, such as [S2, N1]"]
    generate["generate (streams chat:text),<br/>'Me' rewritten as 'you'"]
    cite["cite: keep only labels that were sent;<br/>map each to a store::Citation<br/>(segment id and time, or notes passage)"]
    save["Store::insert_chat_exchange<br/>question and answer together"]
    done["chat:done"]

    start --> load --> history --> label --> fitsAll
    fitsAll -- "yes" --> prompt
    fitsAll -- "no" --> retrieve --> empty
    empty -- "no" --> notCovered --> save
    empty -- "yes" --> prompt
    prompt --> generate --> cite --> save --> done
```

- Answers come from the transcript and **My notes**, never from the summary.
- If you cancel a question, or it fails, the app does not save it. The window puts it back in the question box.
- The window shows each citation as a button. A transcript time scrolls the transcript to that segment (`showSegment`). **My notes** opens the notes with the passage selected.

## Where the code is

| Concern | Code |
|---|---|
| Worker, queue, busy rules, idle unloading | `src-tauri/src/llm/worker.rs`, `src-tauri/src/llm/worker/` |
| Keeping one model loaded, `KeepLoaded` | `src-tauri/src/llm/resident.rs` |
| llama.cpp loading, context sizing, sampling, streaming | `src-tauri/src/llm/llama.rs` |
| Chat templates | `src-tauri/src/llm/template.rs` |
| Summary prompts, condensing, titles, "you" for "Me" | `src-tauri/src/summarize/` |
| Chat retrieval, prompt, citations, saving | `src-tauri/src/chat/`, `src-tauri/src/store/chat.rs` |
| Measuring summary and chat quality | `src-tauri/examples/summary_eval.rs`, `src-tauri/examples/chat_eval.rs`, `src-tauri/examples/eval/fixture.rs`, `scripts/benchmark/run.ts` |
