# Chat: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/chat/answer.rs`

- `const MARGIN_TOKENS: usize = 64;`: Slack for tokenizer differences between counting and generating.
- `pub fn answer_tokens(context: usize) -> usize`: Room for the answer: a quarter of the context, at most 1,024 tokens.
- `fn history_tokens(context: usize) -> usize`: Room for earlier questions and answers: an eighth of the context.
- `pub fn answer(`: Answers the question. The meeting goes to the model whole when it fits, and otherwise only the parts that match the question. When nothing matches, the answer says so without asking the model. Text streams through `on_text`, and the answer calls the note-taker "you".
- `let mut model = FakeModel::new(1024, "Ok.");`: An eighth of 1,024 is 128 tokens: room for the newest turn only.

### `src-tauri/src/chat/citations.rs`

- `File overview`: Finds the source labels an answer cites, such as `[S3]` or `[S3, N1]`. The prompt labels each transcript segment `S<n>` and each notes passage `N<n>`. Answers cite them in square brackets. Only labels that were sent to the model become citations; anything else is dropped.
- `const MAX_GROUP_BYTES: usize = 80;`: Longest bracketed group considered a citation, in bytes.

### `src-tauri/src/chat/prompt.rs`

- `pub answer: String,`: Without citations: their labels referred to that question's sources.

### `src-tauri/src/chat/retrieve.rs`

- `File overview`: Picks the parts of a meeting that match a question, for a meeting too long to send whole. One meeting is small enough to score in memory each time.
- `let mut frequency: HashMap<&str, usize> = HashMap::new();`: Rarer words count for more.
- `scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));`: Highest score first; earlier in the meeting breaks ties.
