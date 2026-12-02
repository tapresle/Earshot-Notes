# Summaries: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/examples/summary_eval.rs`

- `File overview`:

  ```text
  Summarizes synthetic meetings with a real model and checks which planted
  specifics survive into the notes (#70). Summary quality can't be asserted in
  tests, so this is a tool for comparing prompts, sampling, and approaches.

    cargo run --release --example summary_eval -- \
      --model tests/models/Qwen3.5-4B-Q4_K_M.gguf \
      [--sampling faithful|gemma4] [--context TOKENS] [--approach single|extract] \
      [--noisy] [--pad MINUTES] [--terms "Name One, Name Two"] [--json] \
      tests/fixtures/meetings/*.json

  `--json` prints one JSON object per meeting instead of Markdown, with load
  time, time to the first text, writing speed, and token counts, for the
  model benchmark (`npm run benchmark`, #8).

  Known models run with their registry context limit, as in the app.
  `--context` sets the limit instead; a small value forces long-meeting
  condensing, which is how the "chunked" approach is measured. `--noisy`
  makes each transcript look like real speech recognition output (set
  `SHOW_TRANSCRIPT=1` to print the transcript each meeting was summarized from) (see
  [`noisy`]) without touching the planted specifics. `--pad MINUTES` spreads
  the meeting across that many minutes of unrelated status updates (see
  [`padded`]), to test whether specifics survive a long meeting.

  Each meeting also reports the heading each specific landed under, and can
  require groups of specifics to share a heading (`together`, #162). A
  fixture without a `title` is untitled: it's summarized under the app's
  default title and then named with the app's title code, and the title is
  checked against `title_words`. The prompt's own examples are forbidden in
  every meeting that doesn't contain them, because finding one in the notes
  means the model copied it.
  ```
- `const PROMPT_EXAMPLES: &[&str] = &[`: Examples the summary prompts give, and the ones they gave before #162. Notes for a meeting that doesn't contain one have copied it from the prompt.
- `let limit = options.context.unwrap_or_else(||`: Like the app, a known model runs with its registry limit. Matching by file name avoids hashing the model on every run.
- `struct Recorder<'a>`: Passes every call to the model through and keeps each reply, so the condensed parts can be checked as well as the final notes.
- `fn me_as_name(notes: &str) -> usize`: Counts "Me" written as a word with a capital M. Notes have no reason to use it: the note-taker should be "you".
- `struct Lcg(u64);`: A small fixed-seed generator, so noisy transcripts are the same every run.
- `fn noisy(clean: &[(Source, i64, String)]) -> Vec<(Source, i64, String)>`: Makes a clean transcript look like speech recognition output from a real call: lowercase starts, dropped punctuation, fillers, sentences split across segments, small talk, and echo (the other side's words picked up again by the microphone, as happens without headphones). Planted specifics stay intact, so the checks still apply.

### `src-tauri/src/summarize/instructions.rs`

- `File overview`: Your own summary instructions, which replace `prompt::DEFAULT_INSTRUCTIONS`. Only your text is stored, so without it summaries follow the default of whichever version of the app runs them. Never log the text.
- `let store = Store::open_in_memory().unwrap();`: A stored value is never compared with or rewritten to the current default when read, so an update that changes the default keeps it.

### `src-tauri/src/summarize/job.rs`

- `pub instructions: String,`: The instructions for writing the notes, read when the summary was requested, so saving new ones doesn't change it.
- `fn name_untitled(`: Names a meeting that still has the default title from its saved summary, and returns the new title. Never fails the summary: a problem is logged and the meeting keeps the default title.
- `if store.get_meeting(meeting_id)?.meeting.title != DEFAULT_TITLE`: Re-read the title, since you may have renamed the meeting while the summary ran.
- `Some(title) => Ok(store.name_untitled_meeting(meeting_id, &title)?),`: Saved only if the title is still the default, so a rename made during generation wins.

### `src-tauri/src/summarize/note_taker.rs`

- `File overview`: Writes "you" where the model calls the note-taker "Me" (#100). The transcript labels the note-taker's lines "Me", and models copy the label as a name: "Me suggested a fix", "(Me)" as a task's owner. Asking the model to write "you" instead made it credit participants' tasks to the note-taker, so the word is replaced in its output. Works on streamed text: only a word that could still become "Me" is held back.

### `src-tauri/src/summarize/prompt.rs`

- `pub const DEFAULT_INSTRUCTIONS: &str = "You write meeting notes after a meeting ends, f...`: The built-in instructions for writing a summary. You can replace them in **Settings** (see `summarize::instructions`); `READING_RULES` always follows.
- `pub const READING_RULES: &str = "- The transcript comes from speech recognition and mis...`: How to read the meeting data, added after the instructions in use, custom or default, so custom instructions can't change how the input is read. They continue the default's last list without a heading of their own: a separate "Reading the meeting" section made Qwen3.5 4B write only next steps for long, noisy meetings (#161).
- `pub fn windows(lines: &[String], costs: &[usize], budget: usize) -> Vec<String>`: Groups lines into windows whose token count stays within `budget`, given each line's token count. A single line over budget gets a window of its own.

### `src-tauri/src/summarize/run.rs`

- `pub fn summary_tokens(context: usize) -> usize`: Room for the finished notes: a quarter of the context, at most 4,096 tokens. Output room comes out of the same context as the transcript, so a larger share would push meetings into condensing sooner, which loses detail.
- `const MARGIN_TOKENS: usize = 64;`: Slack for tokenizer differences between counting and generating.
- `fn missing_next_steps(`: Writes the Next steps section when the instructions ask for one and the notes left it out, from the notes and what they were written from: Qwen3.5 4B often stops after the last topic. Empty when nothing needs adding.
- `let overhead = generator.prompt_tokens(&part_messages(`: Too long for one pass: condense in parts until the parts fit together.

### `src-tauri/src/summarize/title.rs`

- `const MAX_TITLE_TOKENS: usize = 48;`: Room for the reply. A title of 15 words needs about half.
- `fn trim_edges(mut text: &str) -> &str`: Removes wrapping quotes, emphasis, whitespace, and trailing punctuation, repeating until none are left, since models nest them (`"**Title**."`).
