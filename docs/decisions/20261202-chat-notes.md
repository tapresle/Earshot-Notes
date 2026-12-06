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
- In a test: an eighth of 1,024 is 128 tokens. That is room for only the newest question and answer.
  Code: `let mut model = FakeModel::new(1024, "Ok.");`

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
- The highest score comes first. When two scores are the same, the part from earlier in the meeting comes first.
  Code: `scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));`
