# Voice groups

## Notes

**Group speakers by voice** (#27) puts the lines of each participant in a group, by the sound of the voice. It uses only the **Meeting Participants** audio. It fills the gaps in the names from Zoom and Slack: lines with two voices, short lines, and lines where you talk over someone. The engine is sherpa-onnx with the CAM++ voice model. The tests on #27 chose this engine and its settings.

### `src-tauri/src/voices/mod.rs`

- The default threshold comes from one real Zoom call with 4 known speakers. Zoom named 161 of its 187 participant lines. In each of 300 tests, some Zoom names were hidden, and the app grouped and named the lines again. The test checked the name that each hidden line got.
- Below 0.42, two speakers became one group. Then 10% of the hidden lines got the name of the wrong person. From 0.42 to 0.50, each speaker had a group of its own, and only 0.6% got a wrong name. Higher thresholds split one speaker into more `Speaker N` groups.
- The best score was at 0.42, but that is only 0.01 above the point where two speakers join. On a different call, that point can move. A threshold that is too low gives wrong names with no warning. A threshold that is too high gives only extra `Speaker N` groups, and a rename fixes them. So the default is 0.48, near the middle of the good range. With half the names hidden, it named 93.8% of the lines correctly. At 0.42, the result was 95.7%.
  Code: `pub const DEFAULT_THRESHOLD: f32 = 0.48;`

### `src-tauri/src/voices/live.rs`

- Each transcript line is one turn. Earshot Notes makes one voice embedding for each line. It does not use the pyannote model to find turns. The Rust API of sherpa-onnx can run pyannote only on the whole meeting at once, and that uses memory for the whole meeting. One line is at most 28 seconds, so memory stays small. On a real 50 minute call, the peak was 236 MB. The built-in diarizer used 2.7 GB.
  Code: `match model.embed(samples) {`
- The model loads the first time that a line needs it, not when the app starts. Most people never turn on voice groups, so they never pay for the model in memory.
  Code: `if self.model.is_none() && self.model_path.is_file() {`

### `src-tauri/src/startup/transcription.rs`

- The worker makes the embedding while the meeting records, from the audio that it already has for the transcript. So Earshot Notes never writes audio to disk for voice groups, and **Keep audio recordings** can stay off.
  Code: `voices.on_line(&store, segment.id, &job.samples);`

### `src-tauri/src/voices/job.rs`

- Voice groups can be on only while Zoom or Slack names speakers. A group gets a real name only from a call app. Without one, every group is only `Speaker N`, and you can't tell which is which. The job checks this again, so a stale setting can't run it.
  Code: `if enabled && !names_on(store)? {`
- The job runs only on a meeting where Zoom or Slack named at least one line. A meeting with no names can't put a name on a group.
  Code: `if !store.has_call_names(meeting_id)? {`
- Each stop groups all the lines of the meeting again, not only the new ones. So a meeting that you stop for a break and start again gets one set of groups. The embeddings are stored, so the job needs no audio from before the break.
  Code: `let lines = store.voice_lines(meeting_id)?;`
- The embeddings stay for about one day after the meeting starts. They are a print of each voice. One day is enough to stop and start again after a break. The app deletes old ones when it starts, after each stop, and every hour while it is open. While the app is closed, nothing deletes them.
  Code: `pub const EMBEDDINGS_KEPT_MS: i64 = 24 * 60 * 60 * 1000;`
- Turning the setting off deletes every embedding at once. Turning off both call apps also turns the setting off.
  Code: `let deleted = store.delete_all_voice_embeddings()?;`
- The job runs after the last line of a stop is transcribed and before the summary is queued. The summary copies the transcript when it is queued, so it must see the groups. The summary runs after a failed job too, because the job gives its result to the report and never stops the summary.
  Code: `report(group_after_stop(store, model_installed, meeting_id, now_ms));`

### `src-tauri/src/voices/cleanup.rs`

- The thread waits for an hour, deletes the old embeddings, and starts again. The wait stops while the Mac sleeps, so a check can come up to an hour after the Mac wakes. The check itself compares clock times, so one check deletes everything that got too old during the sleep. The one exception is a meeting that you stopped after the wait began. The next check, an hour later, deletes its embeddings.
  Code: `|| thread::sleep(TIME_BETWEEN_CHECKS),`
- A stop marks the meeting as ended before its last lines are transcribed and grouped. So the check deletes only the embeddings of meetings that ended before its wait began. Then the Mac was awake for at least an hour after the stop, and the grouping had time to finish. An "ended an hour ago" rule fails when you stop a recording and close the lid at once: after a long sleep, the clock says that the meeting ended days ago, but the grouping did not run.
  Code: `delete_expired(store, now_ms(), wait_began_ms);`

### `src-tauri/src/voices/labels.rs`

- A group takes a name when it has at least 2 named lines and more than half of them have that name. One name can be wrong when two people talk at once. Two names that agree are much less likely to be wrong.
  Code: `(named >= MIN_NAMED_LINES && count * 2 > named).then_some(*name)`
- A name from Zoom or Slack, or a name that you gave, is a fixed name. The job never changes it. The job changes only lines that it labeled before, or lines with no name.
  Code: `.filter(|(line, _)| !has_fixed_name(line))`
- Fixed names count as votes, even when one looks like `Speaker 2`. A label that the job wrote does not count, because the numbers can change when the job runs again.
  Code: `.filter(|name| has_fixed_name(line) || !is_automatic(name))`
- A number that is already a fixed name is skipped. Without this, a merge into `Speaker 1` can leave two groups with the name `Speaker 1`. Only a group with a line to label gets a number, so the numbers have no gaps, except for the skipped numbers.
  Code: `if !taken.contains(label.as_str()) {`
- The names on lines without an embedding are taken too. When you continue a meeting after its embeddings are deleted, the job can't compare the old `Speaker 1` with the new voices. Without this, a different person could also become `Speaker 1`. An extra number is easy to correct with a rename. A wrong shared name is not.
  Code: `.chain(other_names.iter().map(String::as_str))`

### `src-tauri/src/store/voices.rs`

- A rename changes every participant line with that name in one meeting. So a rename to a name that is already in the meeting merges the two speakers, and no other code is needed for a merge.
  Code: `WHERE meeting_id = ?1 AND source = 'them' AND speaker = ?2`
- A rename clears the voice group of each line. Then the line has a fixed name, the same as a name from Zoom. A rename or a merge stays after a break, when the job groups the meeting again.
  Code: `"UPDATE transcript_segments SET speaker = ?3, voice_group = NULL`

### `src-tauri/src/voices/cluster.rs`

- The clustering is average linkage on cosine similarity. It joins two groups when the average similarity of all their pairs of lines is at or above the threshold. It needs only the threshold, not the number of speakers. It is the method that the test on the real call used.
  Code: `pub fn average_linkage(embeddings: &[Vec<f32>], threshold: f32) -> Vec<usize> {`
- The nearest neighbor chain finds the same groups as the plain method, but in about n² steps, not n³. The real 50 minute call had 187 lines of participants, so a 3 hour meeting can have about 700. The plain method would take a long time for that. A test compares the two methods on random data.
  Code: `fn nearest_neighbor_chain(n: usize, similarity: &mut [f32]) -> Vec<Merge> {`
- Groups get numbers in the order that they first speak. So the labels go `Speaker 1`, `Speaker 2`, and so on, from the start of the meeting.
  Code: `fn in_order_of_first_appearance(groups: &mut UnionFind, n: usize) -> Vec<usize> {`

### `scripts/fetch-native.sh`

- Earshot Notes links the static sherpa-onnx library without text to speech. The app does not use text to speech, and that version is smaller. The library adds about 17 MB to the app. It needs no dylib in the bundle and no new entitlement.
  Code: `SHERPA_ARCHIVE="sherpa-onnx-v$SHERPA_VERSION-osx-arm64-static-no-tts-lib"`
- The build script of `sherpa-onnx-sys` downloads the library from GitHub and checks no checksum. So this script downloads it and checks its SHA-256. `SHERPA_ONNX_LIB_DIR` in `src-tauri/.cargo/config.toml` points the crate at it, so the crate never downloads anything. A test fails when this version is not the version of the crate.
  Code: `SHERPA_SHA256="c59422852f4af8d8efbc797785b9e0c0b09c973b2fc01020b375f33b08e71d2c"`
- The test voice model comes from a mirror on Hugging Face, because the other fetches here use Hugging Face. It has the same SHA-256 as the file in the sherpa-onnx release on GitHub.
  Code: `TEST_VOICE_REPO="csukuangfj/speaker-embedding-models"`

### `src-tauri/deny.toml`

- `libbz2-rs-sys` has the short bzip2 license, which is permissive. The build script of sherpa-onnx uses it to unpack files. It is not in the app. So it gets an exception for that one crate, not a place in the list of allowed licenses.
  Code: `crate = "libbz2-rs-sys"`

## Decisions

### When the app deletes voiceprints

The app deletes the voiceprints of a meeting about one day after the meeting starts. It checks when it starts, after each stop, and every hour while it is open. The texts in the app say "about one day", and say what happens when the app is closed.

Options considered:

- **Only at the start and after a stop.** The app can stay open in the menu bar for days with no recording. Then the voiceprints stay for days too (#467).
- **A daily timer.** The timer stops while the Mac sleeps. On a laptop, a check could come days late.
- **Deletion while the app is closed.** This needs a second program that runs in the background. The next start of the app deletes the voiceprints instead.

## Changes

- 2026-12-16: Merged from `20261214-voice-groups-notes.md`.
- 2026-12-29: Added "When the app deletes voiceprints". Before, the app checked only at the start and after a stop, so voiceprints could stay longer than a day while the app was open.
