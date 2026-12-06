# Embed llama.cpp for summaries

- **Status:** Accepted
- **Date:** 2026-10-03

## Context

Summaries must run on your Mac, with no network connection. Needle comes with Whistle, but it is a model that calls tools. It cannot write a summary of a meeting. So the app needs a second way to run an AI model. That way must:

- use the graphics chip (GPU) on macOS, so it is fast.
- have a path to Windows and Linux.

## Decision

Build llama.cpp into the Rust core, through the `llama-cpp-2` crate. On macOS it uses the GPU through Metal. On Windows and Linux it uses CUDA or Vulkan. A model is one GGUF file. You get a model in one of two ways:

- You import a file that is already on your Mac.
- You start a download yourself, one time.

## Alternatives considered

- **Ollama:** This needs the least code. But you must install a separate app and keep it running.
- **The Cactus engine:** It comes from the same company as Whistle, and it runs Gemma, Qwen, and LFM. But it does not say yet how it works on Windows and Linux desktops.

## Consequences

- The app needs no other program to run a model. The model runs inside the app.
- The recommended model was Gemma 4 E2B (`gemma-4-E2B-it-Q4_K_M.gguf`, 3.1 GB, Apache 2.0). `src-tauri/src/models/mod.rs` pins it by its Hugging Face revision and its SHA-256. [`20261011-recommended-summary-model.md`](20261011-recommended-summary-model.md) replaces it with Qwen3.5 4B, and changes the list of other models.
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
