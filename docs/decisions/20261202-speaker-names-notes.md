# Speaker names: decisions the code can't show

- **Status:** Accepted
- **Date:** 2026-12-06

## Context

**Name speakers in Zoom calls (Beta)** puts a participant's name on lines that would say **Meeting Participants** (#255). Earshot Notes reads who is speaking from the Zoom desktop app's window through the macOS Accessibility API. Zoom has no local API for this. The developer can't test real Zoom calls, so the setting is a beta, and the structure it reads comes from one open-source report for Zoom 7.1.9.

Each entry names the file and the line of code it is about. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/speakers/zoom.rs`

- `pub const MEETING_WINDOW: &str = "zm.meeting.window.main";`: Zoom names its meeting window with this identifier. Only this window is read, so a chat window or the home window can't name anyone.
- `fn tile(description: &str) -> Option<Tile>`: A video tile's description is the name, then states such as "Video off" and "active speaker", split by ", ". The states are read from the end, so a name with a comma in it, such as "Stone, Ava", stays whole. A description that doesn't end in a known state isn't a tile.
- `.filter(|tile| tile.active && !tile.muted)`: Zoom can mark a muted person as the active speaker for a moment. A muted person can't be the voice Earshot Notes hears, so that mark is ignored.
- `0 => {`: Zoom marks no active speaker when only 2 people are in the call. Then every voice from the call is the other person, but only once Earshot Notes knows which tile is you. "(me)" shows only while Zoom's Participants list is open, so 2-person calls get names only then.
- `let shared = |name: &str|`: The same person can show in two tiles, for example in Speaker view, so tiles with the same name count as one person. Two rows with the same name in the Participants list are two people, so that name gives no name.

### `src-tauri/src/speakers/timeline.rs`

- `pub const LAG_MS: i64 = 1200;`: Zoom marks a speaker about 1.2 seconds after they start to talk. A reading is moved back by this much to line up with the audio.
- `pub const HOLD_MS: i64 = 1500;`: Each reading covers 1.5 seconds. Readings come once a second, so the covered times overlap and leave no gaps.
- `Mark::Name(name) if most * 2 > duration && others_small`: A line gets a name only when that name covers more than half of the line, and every other name, crosstalk, or you covers less than a fifth. A wrong name is worse than no name.

### `src-tauri/src/speakers/redact.rs`

- `fn placeholder(&mut self, text: &str) -> String`: Unknown text becomes **Text 1**, **Text 2**, and so on, and the same text gets the same number in one copy. That shows which tile and which row of the Participants list are the same person. A hash would look safer, but anyone with a list of likely names could reverse it.
- `fn known(part: &str) -> bool`: The redaction keeps only phrases the parser also knows. When a bug report shows a new Zoom phrase as a placeholder, add the phrase to the lists in `zoom.rs` or `INTERFACE_PHRASES`. Then the parser reads it, and the next copy shows it.

### `src-tauri/src/speakers/mod.rs`

- `if !(self.enabled)() || !self.window.trusted() {`: The setting is checked before anything else, so with the setting off Earshot Notes never reads Zoom.
- `if !self.logged.insert((meeting_id, reason.clone())) {`: A window Earshot Notes can't read is logged once for each meeting and reason, not once a second. The log line holds no names.
