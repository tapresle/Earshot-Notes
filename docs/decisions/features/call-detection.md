# Call detection

## Notes

These notes were once comments in the code. The code has no comments now (see [Ban code comments](../process/no-code-comments.md#2026-12-02-ban-code-comments)). Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line that the comment sat above, as it read on 2026-12-02. When you change that code, change or remove its note here.

### `src-tauri/src/call_detection.rs`

- Earshot Notes finds calls by watching which apps use the microphone (#28). When a call app holds the microphone for 3 seconds (`HOLD`), Earshot Notes treats it as a call. When that app quits or lets go of the microphone, Earshot Notes waits 5 seconds (`RELEASE`). Then it stops the recording that the call started. A call can start a recording at once. Or Earshot Notes can ask you first, and record only if you choose **Record** within 15 seconds (`ASK_FOR`, #207). **Stop recording when a call ends** adds one more case. If a call holds the microphone while you record, the end of that call stops your recording in the same way (#248).
  Code: the whole module, `call_detection.rs` and `call_detection/`
- Siri, dictation, and voice search open the microphone for a short time. An app must hold the microphone for 3 seconds before it counts as a call, so these never do.
  Code: `pub const HOLD: Duration = Duration::from_secs(3);`
- After the call app lets go of the microphone, Earshot Notes waits 5 seconds before it stops the recording. An app can let go for a moment, for example when it changes to a different microphone. That short gap does not end the recording.
  Code: `pub const RELEASE: Duration = Duration::from_secs(5);`
- When Earshot Notes asks if it should record a call, it waits 15 seconds for your answer. If you do not answer in that time, it does not record the call.
  Code: `pub const ASK_FOR: Duration = Duration::from_secs(15);`
- The runner reads the list of apps every 2 seconds. Earlier, it waited for Core Audio to say that an app started or stopped the use of the microphone. Core Audio never said it. On macOS 27.0.1 and 27.2.1, a listener on `kAudioProcessPropertyIsRunningInput` got no callback when Zoom or Slack started or stopped the microphone (#271). Only the list of processes sent callbacks, and an app joins that list before it starts the microphone. So the app found a call only when something else made it read the list: a launch, the setting, or your own recording. Each read is small, so a read every 2 seconds costs little.
  Code: `pub const READ_EVERY: Duration = Duration::from_secs(2);`

### `src-tauri/src/call_detection/detector.rs`

- Only the apps in this list can start or stop a call (#273). Before, any app counted except Earshot Notes and some macOS services. Then a browser tab or a voice recorder could start a recording that you did not expect. Calls in a browser are not recorded now. A process counts when its bundle ID is a listed ID, or starts with the ID and a dot. Slack and Discord use the microphone in helper apps, such as `com.tinyspeck.slackmacgap.helper`, and the dot rule finds them. The dot rule also stops a look-alike ID such as `us.zoom.xosfake`. New Teams and classic Teams have different IDs, so both are in the list. These two IDs are not tested on a Mac.
  Code: `const CALL_APPS: &[(&str, &str)] = &[`
- FaceTime uses the microphone in the system service `avconferenced`, not in `FaceTime.app`. A test with a FaceTime call showed only `com.apple.avconferenced` with input. A service has no app around it, so its own name is "avconferenced". The list gives the name "FaceTime", and the call uses the name from the list.
  Code: `("com.apple.avconferenced", "FaceTime"),`
- When a call ends, another app can still hold the microphone. That app must hold it for a full 3 seconds from that moment before it starts a new call.
  Code: `for since in self.holding_since.values_mut()`

### `src-tauri/src/call_detection/follow.rs`

- Earshot Notes links your recording to a call only while the call app holds the microphone. Suppose a call lets go of the microphone, and you start a recording in the next 5 seconds. That recording never belongs to the old call. So the end of the old call cannot stop it.
  Code: `fn follow_your_recording(&mut self, calls: &impl Calls) -> bool`
- When the call ends, Earshot Notes reads **Stop recording when a call ends** again. So if you turn the setting off during the call, the recording that you started continues.
  Code: `let yours = self.yours.take() == Some(meeting_id);`
- Each question that Earshot Notes shows has an identifier: `{ids}-1`, `{ids}-2`, and so on. Give each watch an `ids` prefix that no earlier watch used. Then a new question never uses the identifier of a question that macOS still shows or remembers.
  Code: `pub fn new(detector: Detector, ids: impl Into<String>) -> Self`

### `src-tauri/src/call_detection/runner.rs`

- An answer to a question does not need a new list of apps. So the loop waits until a recheck comes, a time limit ends, or the next read is due.
  Code: `loop`
- Many changes can wait at the same time. One new list of apps covers all of them.
  Code: `for signal in signals.try_iter()`

### `src-tauri/src/call_detection/watch.rs`

- During a recording, Earshot Notes watches the microphone only for **Stop recording when a call ends**. So when **Record calls automatically** is off, Earshot Notes watches the microphone only while it records.
  Code: `pub fn watch_wanted(calls: &impl Calls) -> bool`
- The watch can see Earshot Notes open the microphone before the recorder knows the new meeting. So after the recording starts, the watch looks at the list of apps again. Then it finds the call for that recording.
  Code: `if let (true, Some(watch)) = (on, watched.running.as_ref())`
- To stop the watch, Earshot Notes waits for its thread to finish. That thread can be in the middle of a stop of a recording.
  Code: `(false, true) => drop(watched.running.take()),`
- When you quit, Earshot Notes stops the watch. A recording that started or stopped earlier can still ask the watch to check again. After quit, that request cannot start the watch again.
  Code: `let on = !watched.stopped && on();`
- The prefix comes from the time now. So it is different each time the app starts and each time a watch starts, and macOS never sees the same identifier two times.
  Code: `let started = std::time::SystemTime::now()`

### `src-tauri/src/call_detection/app_calls.rs`

- Earshot Notes first checks if a recording is already running. If a call starts during a recording, Earshot Notes does not make a new meeting and then delete it.
  Code: `if let Some(meeting_id) = self.0.state::<Arc<Recorder>>().active_meeting()`
- A recording that a call starts has no title, the same as a meeting that you start from the menu bar. The summary gives it a name later.
  Code: `recording::record_new_meeting(&self.0, "")`

### `src-tauri/src/call_detection/tests.rs`

- In a test: a Slack huddle opens the microphone in two places at the same moment, the Slack helper and `replayd`. Core Audio can list either one first.
  Code: `let slack = app(13040, "com.tinyspeck.slackmacgap.helper", "Slack");`

## Changes

- 2026-12-16: Merged from `20261202-call-detection-notes.md`.
