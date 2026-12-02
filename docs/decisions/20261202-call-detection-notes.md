# Call detection: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/call_detection.rs`

- `File overview`: Notices calls by watching which apps use the microphone (#28). Any app other than Earshot Notes that holds the microphone for [`HOLD`] counts as a call; the recording it started stops [`RELEASE`] after that app quits or lets go of the microphone. A call either starts recording right away, or asks first and records only if you choose **Record** within [`ASK_FOR`] (#207).
- `pub const HOLD: Duration = Duration::from_secs(3);`: How long an app must hold the microphone before it counts as a call, so Siri, dictation, and voice search, which open it briefly, never do.
- `pub const RELEASE: Duration = Duration::from_secs(5);`: How long after the calling app lets go of the microphone the recording stops, so a brief release, such as a switch to another microphone, doesn't end it.
- `pub const ASK_FOR: Duration = Duration::from_secs(15);`: How long the question whether to record a call waits for an answer. With no answer by then, the call isn't recorded.
- `const EXCLUDED_BUNDLES: &[&str] = &[`: System services that hold the microphone without being a call: speech services, and the screen capture service, which opens it alongside a calling app such as Slack.
- `for since in self.holding_since.values_mut()`: An app still holding the microphone after the call ended has to hold it for a full `hold` from now to start a new call.
- `pub fn new(detector: Detector, ids: impl Into<String>) -> Self`: Questions are identified as `{ids}-1`, `{ids}-2`, and so on. Pass an `ids` prefix that no earlier watch used, so a question never reuses the identifier of one macOS still shows or remembers.
- `loop`: Answers need no fresh list, so wait on until a change or a deadline.
- `for signal in signals.try_iter()`: One fresh list covers every change already waiting.
- `(false, true) => drop(running.take()),`: Stopping joins the runner, which may be stopping a recording.
- `let started = std::time::SystemTime::now()`: Unique across launches and watches, so macOS never sees an identifier twice.
- `if let Some(meeting_id) = self.0.state::<Arc<Recorder>>().active_meeting()`: Checked first so a call during a recording doesn't create and delete a meeting.
- `recording::record_new_meeting(&self.0, "")`: Untitled, like a meeting started from the menu bar, so summarizing names it.
- `let slack = app(13040, "com.tinyspeck.slackmacgap.helper", "Slack");`: A huddle opens the microphone in Slack's helper and in replayd at the same moment, and Core Audio may list either first.
