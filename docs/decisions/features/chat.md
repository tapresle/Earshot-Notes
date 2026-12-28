# Chat

## Notes

### `src-tauri/src/chat/answer.rs`

- The tokenizer can count text a little differently when it counts and when it writes. So Earshot Notes keeps 64 extra tokens free.
  Code: `const MARGIN_TOKENS: usize = 64;`
- The answer gets a quarter of the context, and at most 1,024 tokens.
  Code: `pub fn answer_tokens(context: usize) -> usize`
- Earlier questions and answers get an eighth of the context.
  Code: `fn history_tokens(context: usize) -> usize`
- A clear question about one period uses a time window, as the note on `time_window.rs` explains. For other questions, when the whole meeting fits, the model gets all of it. When it does not fit, the model gets only the parts that match the question. If the question's meaningful words are only ask or explain, as in "What is he asking them?", or it starts with "and" and has no other meaningful words, search with the most recent question that still fits in the prompt. The model still answers the question you asked. When no sources fit or match, Earshot Notes says so without asking the model. The text of the answer goes out through `on_text` while the model writes it. The answer calls the person who took the notes "you".
  Code: `fn choose_sources(` and `pub fn answer(`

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

### `src-tauri/examples/chat_eval/recorder.rs`

- This sends every call on to the model, and keeps the last prompt. So the tool can count the sources that the prompt sent.
  Code: `pub struct Recorder<'a>`

### `src-tauri/src/chat/citations.rs`

- This finds the source labels that an answer cites, such as `[S3]` or `[S3, N1]`. The prompt gives each piece of the transcript a label `S<n>`, and each passage of the notes a label `N<n>`. Answers cite them in square brackets. Only labels that Earshot Notes sent to the model become citations. Earshot Notes drops all other labels.
  Code: the whole file
- A group in square brackets longer than 80 bytes is not a citation.
  Code: `const MAX_GROUP_BYTES: usize = 80;`

### `src-tauri/src/chat/notes_request.rs`

- When a question says "notes" or "my note", or asks what you wrote or noted, each passage from your notes also counts as having the word "note". So a question such as "What topics did I list in my notes?" or "What does my note say?" gets your notes, even when no passage has a word of the question. Any "notes" counts, so "Where are the release notes?" also gets all your notes. In "What did Kofi note about the budget?", "note" is a verb, and only the passage about the budget matches. Implicit requests about what you listed, wrote, jotted, noted, or recorded, such as "What topics did I list?" or "What was on my list?", also look up your notes. Words that describe the act of taking notes don't count as transcript matches, but a second clause can still match transcript lines. Filler words, such as "anything", "else", and "during", and the time phrases in `timeframe.rs` don't count as a topic. So "Did I write anything down?" gets all your notes, but "What did I note about the budget?" gets only the notes about the budget.
  Code: `fn for_question(` in `retrieve.rs`, and the whole file

### `src-tauri/src/chat/prompt.rs`

- Earlier answers go back to the model without their citations. Their labels pointed to the sources of that earlier question, not this one.
  Code: `pub answer: String,`

### `src-tauri/src/chat/retrieve.rs`

- When a meeting is too long to send whole, this picks the parts that match the question. One meeting is small enough to score in memory each time.
  Code: the whole file
- A rare word counts for more than a common word.
  Code: `let mut frequency: HashMap<&str, usize> = HashMap::new();`
- A transcript line that says "note" does not match a request such as "What did I write down?", unless another part of the question asks about a note.
  Code: `lines_about_notes_match: bool,`
- A transcript match normally brings the line before and after it. When a multi-part question also asks about your notes, keep a matching transcript line on its own if its neighbors don't fit. For other questions, try one matching line on its own when the main pass chose no transcript line, even when it already chose notes passages.
  Code: `keeps_lines_without_neighbors: bool,` and `picker.add_first_that_fits(`
- The highest score comes first. The sort keeps the order of equal scores. So notes come before the transcript, and an earlier part comes before a later part.
  Code: `scored.sort_by(|a, b| b.0.total_cmp(&a.0));`

### `src-tauri/src/chat/timeframe.rs`

- This finds the period that a question asks about: the start, the middle, or the end of the meeting. The time window hides all other sources, so a wrong match hides the answer. So a question gets the window at once only when it is clear. The next notes say what is clear.
  Code: `pub fn meeting_timeframe(`
- A question can mention a period and still be unclear, such as "What did Priyanka say at the end?". Then chat uses normal search. In a long meeting, the search can find nothing. Then chat uses the period, because some lines from the right time are better than no answer.
  Code: `pub fn mentioned_timeframe(`
- When a question mentions a period but is unclear, the search uses only its topic words. Without this, "at the end" matches a line such as "by the end of the month", and the search looks like it found something.
  Code: `pub fn search_text(`
- A question about your notes gets no window, because the window leaves the notes out. "The release notes" and "What did Kofi note?" are not about your notes.
  Code: `if asks_about_notes(question)`
- A question that compares a period with another time gets no window, because it needs lines from both times. Some words show this, such as "later" and "since".
  Code: `fn names_a_second_time(`
- The word order also shows a comparison. "Did we keep the date we agreed at the start of the meeting?" refers back to an earlier statement and asks about something else. "What did we agree at the start of the meeting?" asks for the statement itself. In a direct question, a word such as "did" comes before "we". Requests such as "Remind me what we agreed" and "What was the date we agreed" also ask for the statement itself.
  Code: `fn refers_back_to_a_statement(`
- The time phrase must name the meeting or call, as in "at the start of the meeting", or the question must have no topic. In "What did they say about the button in the middle?", the button is in the middle, not the talk about it. A question with "not", such as "Why did we not agree at the end?", also counts as having a topic, because its reason can be at another time.
  Code: `fn name_the_meeting(` and `fn has_no_topic(`
- The words initially, finally, early on, and late on count only when the question also names the meeting or call. "Finally" as the first word only introduces the question, so it does not count.
  Code: `fn is_about_the_meeting(`

### `src-tauri/src/chat/time_window.rs`

- A clear question about one period of the meeting, such as "What did we decide at the start?", uses only the transcript in a time window. The window is a quarter of the transcript's elapsed time, with a minimum of one minute and a maximum of ten. The middle window has its center at the midpoint. If the window is too large for the model, keep the lines nearest the requested point and present them in transcript order. Notes have no timestamps, so the window leaves them out. The notes on `timeframe.rs` say which questions are clear.
  Code: `pub struct TimeWindow`

### `src-tauri/src/chat/words.rs`

- "Notes" and "note" count as the same word. The normal rule for word endings would turn "notes" into "not", and then "Why did we not ship?" would match all your notes. "Not" is also a stop word, so it never counts as a match.
  Code: `fn stem(`

## Decisions

### When chat limits a question to one period of the meeting

Chat uses a time window at once only for a clear question about one period. Other questions use normal search. If the search of a long meeting finds nothing, chat uses the period that the question mentions.

Options considered:

- **A window for every time phrase.** This hid notes and later lines that the answer needed (#379).
- **No window.** In a long meeting, the search finds nothing for a question such as "What did we decide at the start?".
- **A local model that classifies each question.** This adds a model call to each question.

## Changes

- 2026-12-16: Merged from `20261202-chat-notes.md`.
- 2026-12-23: Added "When chat limits a question to one period of the meeting".
