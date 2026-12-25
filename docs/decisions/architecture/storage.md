# Storage and vocabulary

## Notes

### `src-tauri/src/commands/meetings.rs`

- This deletes the meeting first, and then cancels its summary or chat answer. If the delete fails, the job continues. If the job saves between the two steps, the database refuses the save, because the meeting is gone. The cancel comes before the delete of the kept audio, so it also happens when that delete fails.
  Code: `fn delete_meeting_in(`

### `src-tauri/src/store/meetings.rs`

- This makes a page from up to `limit + 1` rows. The extra row only shows that there is another page after this one.
  Code: `pub(super) fn from_rows(mut meetings: Vec<Meeting>, limit: u32) -> Self`
- This gives one page of meetings, newest first. It starts after `after`, or at the newest meeting. Each page starts from the last meeting of the page before, found by `(created_at, id)`, not by a count of rows to skip. So the database finds each page fast with its index. Also, when you add or delete a meeting between pages, the next page does not move.
  Code: `pub fn list_meetings(`
- This gives each new meeting an ID that no meeting had since the migration that added `meeting_ids`. SQLite uses the highest ID again after you delete the newest meeting. Then a summary, a chat answer, or kept audio of the deleted meeting could go into a new meeting. So the table `meeting_ids` holds the last ID, and each new meeting takes the next one. The ID and the meeting are saved together. If one fails, neither is saved.
  Code: `fn next_meeting_id(conn: &Connection) -> rusqlite::Result<i64>`
- This gives a name to a meeting that still has the default title, and returns the stored title. It returns `None` when the meeting already has its own title, for example after you renamed it. It also returns `None` when `title`, after cleanup, is the same as the default.
  Code: `pub fn name_untitled_meeting(`

### `src-tauri/src/store/migrations.rs`

- After a migration ships, never change it and never move it in the list. Add new migrations at the end.
  Code: `const MIGRATIONS: &[&str] = &[`

### `src-tauri/src/store/mod.rs`

- If code panics while it holds the lock, SQLite is still in a good state. So Earshot Notes takes the lock back and continues.
  Code: `self.conn.lock().unwrap_or_else(|e| e.into_inner())`

### `src-tauri/src/store/models.rs`

- This setting holds the ID of the selected model. Without it, Earshot Notes uses the newest installed model.
  Code: `const SELECTED_MODEL: &str = "selected_model_id";`
- This records a new model, and does not change the model that summaries use. The model in use stays selected. If this is the first model, it becomes the selected model. Earshot Notes saves the model in use as the selection on purpose. Without a selection, summaries would change to the newest model, which is the one just added.
  Code: `pub fn add_model_keeping_selection(`
- This forgets a model. If the selection pointed to that model, it forgets the selection too. Then summaries use the newest model that is left.
  Code: `pub fn delete_model(&self, id: &str) -> Result<(), StoreError>`
- This gives the selected model. If no model is selected, or the selected model is gone, it gives the newest model.
  Code: `pub fn selected_model(&self) -> Result<Option<ModelRecord>, StoreError>`

### `src-tauri/src/store/search.rs`

- This turns what you typed into one FTS5 prefix query for each word. Each word is in quotes, so FTS5 reads its operators and punctuation as plain text. A word with no letters or digits cannot match anything, so Earshot Notes drops it.
  Code: `fn terms(query: &str) -> Vec<String>`
- This gives one page of the meetings that match `query`, newest first, in pages like `Store::list_meetings`. Each word that you type must be the start of a word in the title, the notes, the newest summary, or the transcript of the meeting. The words can be in different places. Capital letters and accents do not matter. A search with no words lists every meeting.
  Code: `pub fn search_meetings(`

### `src-tauri/src/store/search/excerpt.rs`

- This cuts a long line to a short text around its first match. It cuts between words when there are spaces. The result is a list of plain pieces, not one text with offsets. Rust counts bytes and the window counts UTF-16 units, so an offset would be wrong after an accent or an emoji.
  Code: `pub(super) fn excerpt(text: &str, matched: &[Range<usize>]) -> Vec<ExcerptPiece>`

### `src-tauri/src/store/search/matches.rs`

- FTS5 puts these two control characters around each matched word. So the marks follow the same rules for accents and word starts as the search itself.
  Code: `const MATCH_START: char`
- This runs one query for each word and place, over all meetings on the page. A line that more than one query finds has more of the search words. That number puts the best match first.
  Code: `fn matched_lines(`
- One match is one line of the notes, one line of the summary, or one line of the transcript. The order of the fields breaks a tie between matches with the same number of words: first the place, then the time or the line number.
  Code: `struct Position`
- A search word such as `a-b` can match over a line break. Then one line has only the start mark, and the next line has only the end mark. This marks both parts.
  Code: `fn without_marks(marked: &str) -> (String, Vec<Range<usize>>)`
- Two notes lines with the same text look the same in the sidebar, and both would select the first one. So they count as one match.
  Code: `fn best_first(`

### `src-tauri/src/store/corrections.rs`

- The first edit of a line copies the original words to `heard_text`, if it is empty. Later edits keep that copy. An edit with the same text does not mark the line as edited.
  Code: `SET text = ?2, heard_text = COALESCE(heard_text, text), edited = 1`
- A restore returns the words that transcription heard, with the current vocabulary. Without the vocabulary, its next save would change the line again. A restore does not look for echo again, because a restore that deletes the line would be a surprise.
  Code: `pub fn restore_segment(&self, id: i64) -> Result<TranscriptSegment, StoreError>`

### `src-tauri/src/store/marks.rs`

- **Remove mark** on a line removes every mark that covers the line. If one mark stayed, the line would still be bold after you removed its mark.
  Code: `pub fn remove_marks_on(`
- **Remove mark** in the **Marks** tab removes only that mark. If the mark is already gone, this returns no meeting, and nothing fails. The first removal already told the window.
  Code: `pub fn remove_mark(&self, mark_id: i64) -> Result<Option<i64>, StoreError>`

### `src-tauri/src/store/summaries.rs`

- The window shows only the newest summary of a meeting. The search index holds every summary, so search uses this rule to keep words that are only in an older summary out of the results. The export uses the same rule.
  Code: `const IS_NEWEST_SUMMARY: &str`
- A summary covers the whole meeting only while no transcript line ends after it. So a summary becomes partial when you record more. The code works this out each time it reads a summary, and the stored `is_final` value does not change.
  Code: `s.is_final AND NOT EXISTS (`
- You can restore only when your edits are on one side: in the newest summary, or in the one before it. Two summaries from the model give nothing to restore.
  Code: `SELECT s.edited OR previous.edited FROM summaries previous`
- An edit and a restore both add a copy as the newest summary, and never change an older one.
  Code: `fn copy_as_newest(`
- The clock of the Mac can go back. Then an older summary would have a later time, and it would hide the new one. So a new row never gets a time before the newest row.
  Code: `fn newest_time(`
- An edit or a restore names the summary that you saw. If a newer one replaced it, the code refuses, so it never covers a summary that you did not see.
  Code: `fn current_summary(`

### `src-tauri/src/store/transcribed.rs`

- Echo removal skips a line that you edited. So a participant line that arrives late cannot delete or replace your edit.
  Code: `WHERE meeting_id = ?1 AND source = 'me' AND edited = 0`

### `src-tauri/src/store/transcript.rs`

- This tells where in the meeting a new recording begins, in milliseconds. The first recording starts at 0. A later recording continues the time line of the meeting.
  Code: `pub fn recording_offset(&self, meeting_id: i64) -> Result<i64, StoreError>`
- A crash or a forced quit can leave a recording open. This closes those recordings. Call it one time, when the app starts.
  Code: `pub fn close_interrupted_recordings(&self) -> Result<usize, StoreError>`

### `src-tauri/src/store/vocabulary.rs`

- This saves the vocabulary, and corrects every stored transcript with it, in one transaction. It returns the number of segments whose text changed.
  Code: `pub fn set_vocabulary(&self, vocabulary: &Vocabulary) -> Result<usize, StoreError>`
- This finds the lines that a vocabulary would change, but writes nothing. A save uses the same list. So the count in an offer agrees with what a save does. It skips lines that you edited.
  Code: `fn changes(conn: &Connection, vocabulary: &Vocabulary) -> Result<Changes, StoreError>`

### `src-tauri/src/store/vocabulary/tests.rs`

- In a test: this counts every update to a row of `transcript_segments` from this point on. Each change to the text also builds the search entry of that row again. That is why it is slow to write rows that did not change when there are many meetings.
  Code: `fn count_segment_updates(store: &Store)`
- In a test: the rows are made in SQL. To add them one row at a time from a debug build takes longer than the test.
  Code: `store`
- In a test: a debug build takes about 2 seconds on Apple Silicon. Shared CI runners take several times longer. So this limit finds only a very large slowdown, such as matching that grows with the square of the size. `writes_only_the_segments_it_changes` is the test that stops writes to rows that did not change.
  Code: `assert!(`

### `src-tauri/src/vocabulary.rs`

- The terms go to needle as a C string, one term on each line. So a term cannot hold a NUL or a line break.
  Code: `if entry.chars().any(char::is_control)`

## Decisions

### How meetings get their IDs

Meetings use integer IDs, and the app never uses an ID twice. The table `meeting_ids` holds the last ID.

Options considered:

- **The default IDs of SQLite.** SQLite uses the ID of the newest meeting again after you delete it.
- **`AUTOINCREMENT`.** This needs a rebuild of `meetings`. With foreign keys on, that can delete all notes and transcripts.
- **UUIDs.** The search indexes need integer row IDs. The app has one local database and no sync, so UUIDs add work and no gain.

### How search shows where a meeting matched

Each page of search results has the best match of each meeting and the number of its matches. The match with the most search words is the best one. For a tie, the order is **My notes**, the summary, then the transcript. The other matches of a meeting load when you ask for them, 50 at most. The meetings stay newest first.

Options considered:

- **Every match on each page.** A page has up to 50 meetings, and a long meeting can have hundreds of matches. Most of them would never show.
- **An order by match quality.** This would remove the day headings, and it needs a new way to load pages. It can be a later story.

### Which summaries search covers

The search index holds every summary, and the query uses only the newest one of each meeting. The window shows only the newest summary, so a match in an older one would point to text that you cannot see.

Options considered:

- **An index of only the newest summary.** Each new summary would have to remove the one before it from the index. Those triggers are easier to get wrong.

### How edited transcript lines keep the original words

A line that you edit has a mark, `edited`, and keeps the original words in `heard_text`. The new text is in `text`. The vocabulary and echo removal skip a line with the mark, so they cannot undo or delete your edit. A restore uses `heard_text` and removes the mark.

Options considered:

- **A separate table of edits.** Search, export, summaries, and chat all read `text`. Each of them would have to join the new table.
- **Only `heard_text`, with no mark.** The vocabulary also sets `heard_text`. So the app could not tell your edit from a correction, and the next save of the vocabulary would undo the edit.

### How edited summaries are stored

Each edit adds a new row to `summaries`, with the mark `edited`. The newest row is the summary. A restore also adds a row, which is a copy of the version before. Search and export already read only the newest row, so they use your text with no new rules. The cost is one small row for each save.

Options considered:

- **Change the row in place, and keep the text of the model in a second column.** This works for transcript lines, because other data points to a line by its ID. For a summary, it keeps only the text of the model. It cannot go back to an edit that a new summary replaced.
- **A separate table of edits.** Search, export, and the window would each have to join the new table.

## Changes

- 2026-12-16: Merged from `20261202-storage-notes.md`.
- 2026-12-23: Added "How meetings get their IDs".
- 2026-12-23: Added "How search shows where a meeting matched".
- 2026-12-23: Added "Which summaries search covers".
- 2026-12-23: Added "How edited transcript lines keep the original words".
- 2026-12-24: Added "How edited summaries are stored".
