# Storage and vocabulary

## Notes

### `src-tauri/src/commands/meetings.rs`

- This deletes the meeting first, and then cancels its summary or chat answer. If the delete fails, the job continues. If the job saves between the two steps, the database refuses the save, because the meeting is gone. The cancel comes before the delete of the kept audio, so it also happens when that delete fails.
  Code: `fn delete_meeting_in(`

### `src-tauri/src/store/encrypted.rs`

- SQLite creates a file that is missing, and an empty database accepts any key. So a check of a key uses this, which never creates a file.
  Code: `pub(crate) fn connect_existing(`
- SQLCipher takes any key without an error. The first read of the file shows if the key is right. So this reads the list of tables, and "not a database" then means a wrong key.
  Code: `fn use_key(conn: Connection, key: &DatabaseKey) -> Result<Connection, StoreError>`
- Plain SQLite ignores `PRAGMA key` and writes a file with no encryption. So this first asks for the version of SQLCipher, and stops when there is none.
  Code: `fn require_encryption(conn: &Connection) -> Result<(), StoreError>`

### `src-tauri/src/store/merge.rs`

- This opens and updates a copy of the old database, never the original. Then an old schema gets the newest migrations, and a failed restore leaves the old file as it was.
  Code: `struct WorkingCopy(PathBuf);`
- SQLite cannot attach a database inside a transaction. So the attach comes first, and everything after it is one transaction.
  Code: `"ATTACH DATABASE ?1 AS old KEY ?2"`
- This adds a fixed number to each old ID. A column that a later migration adds is copied with no change here. A new table, or a new kind of reference, needs a rule. The test `every_table_and_every_reference_has_a_merge_rule` fails until you decide.
  Code: `fn copied_value(table: &str, column: &str, offsets: &Offsets) -> Option<String>`
- SQLite moves the merged rows from its log into the database file, and this then asks the disk to keep them. The locked copy is deleted only after that. So a power loss cannot lose both.
  Code: `pub fn write_to_disk(&self) -> Result<(), StoreError>`
- A restored line that you did not edit loses its `heard_text`. So its corrected text becomes the text that the vocabulary starts from. An edited line keeps `heard_text`, because **Restore original** needs it.
  Code: `("transcript_segments", "heard_text") => {`
- The old database can hold a record of another folder that it merged, but whose audio did not move yet. This takes over that record, so the app does not offer that folder again. The record must not name the folder that you restore now. That name then belonged to an older folder.
  Code: `fn carried_restores(`
- Chat citations hold the IDs of transcript lines inside JSON. SQL cannot see them, so this changes them one answer at a time.
  Code: `fn move_citations(tx: &Transaction, last_chat: i64, offset: i64) -> Result<(), StoreError>`

### `src-tauri/src/store/meetings.rs`

- This makes a page from up to `limit + 1` rows. The extra row only shows that there is another page after this one.
  Code: `pub(super) fn from_rows(mut meetings: Vec<Meeting>, newest_by: NewestBy, limit: u32) -> Self`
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
- This records a model, or updates the record that has the same ID. It does not change the model that summaries use. The model in use stays selected. If this is the first model, it becomes the selected model. Earshot Notes saves the model in use as the selection on purpose. Without a selection, summaries would change to the newest model, which is the one just saved.
  Code: `pub fn save_model_keeping_selection(`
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
- A crash or a forced quit can leave a recording open. This closes those recordings. The app can start again days later, so the current time is wrong as the end time. The end is the end of the last line or the last mark, whichever is later. With no lines and no marks, it is the start time (#419). The app calls this at start, and a restore of locked meetings calls it on a copy of the old database.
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

### `src-tauri/src/vault/compare.rs`

- This compares every row, and not only the number of rows. It includes the hidden tables of the search indexes. It compares row IDs too, because the search indexes point to them.
  Code: `pub fn require_same(original: &Connection, copy: &Connection) -> Result<(), CompareError>`

### `src-tauri/src/vault/convert.rs`

- This keeps the original locked until the encrypted copy replaces it. So a second copy of the app cannot write to a file that is about to go away.
  Code: `locked_original: Connection,`
- `sqlcipher_export` leaves the version of the copy at 0. Then every migration would run again, so this copies the version.
  Code: `original.pragma_update(Some("encrypted"), "user_version", version)?;`
- One rename replaces the original, so there is always one whole database. The unfinished copy has a different name, and the next start deletes it.
  Code: `std::fs::rename(&copy.path, path).map_err(from_io)?;`

### `src-tauri/src/vault/keeper.rs`

- This reads the key back after it saves it. Without this check, the app could encrypt your meetings with a key that is not there at the next start.
  Code: `pub fn save_and_check(`

### `src-tauri/src/vault/key.rs`

- The recovery key leaves out I, L, O, and U. When you type I, L, or O, it reads them as 1, 1, and 0. Capital letters, spaces, and hyphens do not matter.
  Code: `fn character_value(char: char) -> Option<u8>`

### `src-tauri/src/vault/locked.rs`

- After the merge, the meetings are back. A problem with their audio is then not an error of the restore. The next start tries to move the audio again.
  Code: `audio_moved = false;`

### `src-tauri/src/vault/open.rs`

- The keychain can say "no key" or give an error that passes, such as a locked keychain. Only "no key" and "wrong key" show the recovery screen. An error that passes never offers to continue without the meetings.
  Code: `pub fn open(place: &Place, on_converting: &dyn Fn()) -> Result<Store, OpenError>`
- This checks again that the saved key does not open the database before it moves it. So it never sets aside a database that opens. The check changes nothing on the disk.
  Code: `pub fn continue_without_meetings(place: &Place, date: &str) -> Result<(), ContinueError>`

### `src-tauri/src/vault/set_aside.rs`

- The folder has a name that ends in `.moving` until every file is in it. The next start finds that name and finishes the move before it opens anything. So a new database never starts beside half of the old files.
  Code: `pub fn finish_moves(dir: &Path, keeper: &dyn KeyKeeper) -> Result<(), SetAsideError>`

- A new folder gets a higher number than every folder of that day, also when a lower number is free. A record of an unfinished restore names its folder. With a used name, it could move or delete the wrong meetings.
  Code: `fn unused_name(dir: &Path, date: &str) -> io::Result<String>`
- A rename replaces a file that is already there. So this stops when the old database already moved. Without this check, an empty file could replace it.
  Code: `fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()>`

### `src-tauri/src/vault/state.rs`

- Only one change to the database file or its key runs at a time. Each change takes this lock first, and then checks if it is still allowed.
  Code: `pub fn change_alone(&self) -> MutexGuard<'_, ()>`

### `src-tauri/src/vocabulary.rs`

- The terms go to the Cactus engine as a C string, one term on each line. So a term cannot hold a NUL or a line break.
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

### Encryption of the meeting database

SQLCipher encrypts the whole database, always, with no setting. The key is random, and it is in the protected keychain of macOS. macOS gives it only to a program that is signed with the certificate of Earshot Notes and has its provisioning profile. #413 tested this. SQLCipher comes from the `bundled-sqlcipher` feature of `rusqlite`, and uses the encryption functions in macOS.

The costs are SQLite 3.54.1 instead of 3.55.0, and slower searches for very common words. In the worst case that #413 measured, with 720,000 transcript lines, a search took 344 ms instead of about 144 ms.

Options considered:

- **No encryption, only file permissions.** Any program that you run, such as a terminal tool, can read the file.
- **Encryption of single columns.** The search indexes hold the words of the meetings, so they would stay readable.
- **The older login keychain.** Another program can ask for the key, and one click gives it away.
- **A password that you type at each start.** The app opens at login and records from the menu bar, so it must open without you.

### Form of the recovery key

The recovery key is the key of the database, written as 56 letters and numbers in groups of four. The last characters are a check. There is one key, so nothing else has to be kept in step.

Options considered:

- **A second key that unlocks the first one.** This lets you change the recovery key, but it needs one more secret file beside the database. A copy of the folder without that file would be lost.
- **A list of words.** It is easier to say aloud, but it needs a word list, and most people paste the key from a password manager.

### How an existing database becomes encrypted

The first start after the update makes an encrypted copy, compares it with the original, and replaces the original with one rename. The original stays when anything fails, and the next start tries again. No unencrypted copy stays behind.

Options considered:

- **Encrypt when you choose to.** Then most databases would stay readable, and the app would need both paths for a long time.
- **Keep the original as a backup.** It would leave the readable file that this story removes.
- **Compare only the number of rows.** It is faster, but it cannot see a changed value.

### What happens to a database you can't open

Earshot Notes never deletes or replaces it. The recovery screen asks for the recovery key. **Continue without my meetings** moves the database and the kept audio into a folder, `earshot-locked-<date>`, and starts with an empty database and a new key. The audio moves too, because the new meetings start again from number 1, and audio is found by that number. When the keychain has an error that can pass, the app offers only **Try again**.

Options considered:

- **Start with an empty database at once.** You would think that your meetings are gone.
- **Leave the audio in place.** A new meeting could then show or delete the audio of an old one.

### How a restore joins two databases

A restore copies the old meetings into the current database, in one transaction, and adds a fixed number to each old ID. Then it moves the kept audio to the new numbers. Your current settings stay. Models and voiceprints are not copied: models have paths that can be wrong, and voiceprints live for only about one day. A row in `settings`, written in the same transaction, remembers audio that still has to move.

The vocabulary is a setting, so it stays behind. A restored line keeps its corrected text, and that text becomes the base for later changes of the vocabulary. The cost is that you can no longer undo an old correction on a restored line. Lines that you edited still keep the words that were heard.

The old database can itself hold an unfinished restore of another folder. The restore takes over that record in the same transaction, and finishes it. When you restore the other folder first, its meetings appear two times. Nothing is lost, and this is rare, so it stays as it is.

Options considered:

- **Copy the old vocabulary.** It would change your current settings.
- **A mark in a folder that was merged.** It would hide the folder also when you cannot open the database that has its meetings. That folder can then be the only copy that you can open.
- **Switch back to the old database.** The meetings that you made after **Continue without my meetings** would disappear.
- **Keep the old IDs.** They are the same as the IDs of the new meetings.
- **Export and import as Markdown.** This loses chats, citations, marks, and transcript times.

### Data folder of development builds

A build without the keychain entitlement uses the folder `com.tedpresley.earshot.dev`, with its own encrypted database, and a key in a file. It copies the downloaded models of the installed app one time. So a development build never touches real meetings.

Options considered:

- **The same folder, with no encryption.** A development build could write readable meetings, or see the real database as damaged.
- **No start without the entitlement.** Contributors do not have the certificate, so they could not run the app.

## Changes

- 2026-12-16: Merged from `20261202-storage-notes.md`.
- 2026-12-23: Added "How meetings get their IDs".
- 2026-12-23: Added "How search shows where a meeting matched".
- 2026-12-23: Added "Which summaries search covers".
- 2026-12-23: Added "How edited transcript lines keep the original words".
- 2026-12-24: Added "How edited summaries are stored".
- 2026-12-27: Added "Encryption of the meeting database".
- 2026-12-27: Added "Form of the recovery key".
- 2026-12-27: Added "How an existing database becomes encrypted".
- 2026-12-27: Added "What happens to a database you can't open".
- 2026-12-27: Added "How a restore joins two databases".
- 2026-12-27: Added "Data folder of development builds".
- 2026-12-27: Changed "How a restore joins two databases". Restored lines keep their corrected text, because the next change of the vocabulary undid it. A restore also takes over unfinished restores, because a merged folder was offered again.
