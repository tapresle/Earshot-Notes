# Storage and vocabulary: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/store/meetings.rs`

- `pub(super) fn from_rows(mut meetings: Vec<Meeting>, limit: u32) -> Self`: Builds a page from up to `limit + 1` rows; the extra row only signals that another page follows.
- `pub fn list_meetings(`: One page of meetings, newest first, starting after `after` (or at the newest meeting). Pages are keyed on `(created_at, id)` rather than an offset, so each page is an index seek, and meetings created or deleted between pages don't shift the next one.
- `pub fn name_untitled_meeting(`: Names a meeting that still has the default title, and returns the stored title. Returns `None` when the meeting already has a title of its own, for example from a rename, or when `title` normalizes to the default.

### `src-tauri/src/store/migrations.rs`

- `const MIGRATIONS: &[&str] = &[`: Never edit or reorder an entry once it has shipped. Append new migrations.

### `src-tauri/src/store/mod.rs`

- `self.conn.lock().unwrap_or_else(|e| e.into_inner())`: A panic while holding the lock can't leave SQLite in a torn state, so recover.

### `src-tauri/src/store/models.rs`

- `const SELECTED_MODEL: &str = "selected_model_id";`: The setting that holds the selected model's id. Without it, the newest installed model is used.
- `pub fn add_model_keeping_selection(`: Records a newly installed model without changing which model summaries use: the model in use stays selected, and a first model becomes the selection. The model in use is pinned because, with no explicit choice, summaries fall back to the newest model.
- `pub fn delete_model(&self, id: &str) -> Result<(), StoreError>`: Forgets a model, and the selection if it pointed at that model, so summaries fall back to the newest remaining one.
- `pub fn selected_model(&self) -> Result<Option<ModelRecord>, StoreError>`: The selected model, or the newest one if none is selected or the selection no longer exists.

### `src-tauri/src/store/search.rs`

- `fn terms(query: &str) -> Vec<String>`: Turns what the user typed into one FTS5 prefix query per word. Each word is quoted, so FTS5 operators and punctuation in it are taken literally. Words with no letters or digits are dropped, since they can't match.
- `pub fn search_meetings(`: One page of the meetings that match `query`, newest first, paged like [`Store::list_meetings`]. Every word in the query must start a word somewhere in the meeting's title, notes, or transcript; case and accents are ignored. A query with no words lists every meeting.

### `src-tauri/src/store/transcript.rs`

- `pub fn recording_offset(&self, meeting_id: i64) -> Result<i64, StoreError>`: How far into the meeting a recording starting now begins, in milliseconds. The first recording starts at 0; a later one continues the meeting's timeline.
- `pub fn close_interrupted_recordings(&self) -> Result<usize, StoreError>`: Closes recordings left open by a crash or forced quit. Call once at startup.

### `src-tauri/src/store/vocabulary.rs`

- `pub fn set_vocabulary(&self, vocabulary: &Vocabulary) -> Result<usize, StoreError>`: Saves the vocabulary and corrects every stored transcript with it, in one transaction. Returns how many segments' text changed.
- `fn count_segment_updates(store: &Store)`: Counts every row update on `transcript_segments` from here on. Each text update rebuilds that row's search entry, which is what makes rewriting unchanged rows slow on a large archive.
- `store`: Generated in SQL: inserting row by row from a debug build takes longer than the test.
- `assert!(`: A debug build takes about 2 seconds on Apple Silicon, and shared CI runners take several times longer. The limit catches only a blowup, such as quadratic matching; `writes_only_the_segments_it_changes` guards against rewriting unchanged rows.

### `src-tauri/src/vocabulary.rs`

- `if entry.chars().any(char::is_control)`: Terms reach needle as a C string of lines, so they can't hold a NUL or a line break.
