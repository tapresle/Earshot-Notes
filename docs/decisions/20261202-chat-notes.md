# Chat: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These notes were once comments in the code. The code has no comments now (see [Ban code comments](20261202-no-code-comments.md)). Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line that the comment sat above, as it read on 2026-12-02. When you change that code, change or remove its note here.

## Decisions

### `src-tauri/src/chat/answer.rs`

- The tokenizer can count text a little differently when it counts and when it writes. So Earshot Notes keeps 64 extra tokens free.
  Code: `const MARGIN_TOKENS: usize = 64;`
- The answer gets a quarter of the context, and at most 1,024 tokens.
  Code: `pub fn answer_tokens(context: usize) -> usize`
- Earlier questions and answers get an eighth of the context.
  Code: `fn history_tokens(context: usize) -> usize`
- This answers your question. When the whole meeting fits, the model gets all of it. When it does not fit, the model gets only the parts that match the question. When nothing matches, Earshot Notes says so, and does not ask the model. The text of the answer goes out through `on_text` while the model writes it. The answer calls the person who took the notes "you".
  Code: `pub fn answer(`

### `src-tauri/src/chat/answer/tests.rs`

- In a test: an eighth of 1,024 is 128 tokens. That is room for only the newest question and answer.
  Code: `let mut model = FakeModel::new(1024, "Ok.");`

### `src-tauri/examples/chat_eval.rs`

- This tool asks the questions in each meeting fixture with a real model, through the chat code of the app (#285). Then it scores each answer. A test cannot judge how good an answer is. So use this tool to compare models and changes to the chat prompt.

  ```bash
  cargo run --release --example chat_eval -- \
    --model tests/models/Qwen3.5-4B-Q4_K_M.gguf \
    [--context TOKENS] [--noisy] [--pad MINUTES] [--terms "Name One, Name Two"] [--json] \
    tests/fixtures/meetings/*.json
  ```

  - Each question in the `questions` list of a fixture has `ask`, `expect`, `forbid`, `cite`, `cite_notes`, and `history`. `cite` lists every fixture line that supports the answer. `cite_notes` lists text from the notes passages that support it. A question with `"answerable": false` has no answer in the meeting.
  - The tool counts the `expect` entries found and the `forbid` entries found. It counts each citation as right when it points to a line in `cite` or a passage in `cite_notes`.
  - A refusal is the sentence that the chat prompt requires (`NOT_COVERED`). An answer that says the same thing in other words does not count as a refusal.
  - `--context` sets a small context. Then the meeting does not fit, and the tool tests retrieval. It reports how many sources it sent.
  - `--json` prints one JSON object for each question. The model benchmark uses it (`npm run benchmark`).

  Code: the whole file
- The earlier questions and answers come from the fixture, not from the model. So each question gets the same history every time, and one bad answer does not change the next question.
  Code: `fn history(pairs: &[(String, String)]) -> Vec<ChatMessage>`
- This sends every call on to the model, and keeps the last prompt. So the tool can count the sources that the prompt sent.
  Code: `struct Recorder<'a>`

### `src-tauri/src/chat/citations.rs`

- This finds the source labels that an answer cites, such as `[S3]` or `[S3, N1]`. The prompt gives each piece of the transcript a label `S<n>`, and each passage of the notes a label `N<n>`. Answers cite them in square brackets. Only labels that Earshot Notes sent to the model become citations. Earshot Notes drops all other labels.
  Code: the whole file
- A group in square brackets longer than 80 bytes is not a citation.
  Code: `const MAX_GROUP_BYTES: usize = 80;`

### `src-tauri/src/chat/prompt.rs`

- Earlier answers go back to the model without their citations. Their labels pointed to the sources of that earlier question, not this one.
  Code: `pub answer: String,`

### `src-tauri/src/chat/retrieve.rs`

- When a meeting is too long to send whole, this picks the parts that match the question. One meeting is small enough to score in memory each time.
  Code: the whole file
- A rare word counts for more than a common word.
  Code: `let mut frequency: HashMap<&str, usize> = HashMap::new();`
- Each passage from your notes also counts as having the word "notes". So a question such as "What topics did I list in my notes?" gets your notes, even when no passage has a word of the question. Before this, the notes never reached the model in a long meeting.
  Code: `words.insert(stem("notes"));`
- The highest score comes first. When two scores are the same, the part from earlier in the meeting comes first.
  Code: `scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));`
