# Speaker names: decisions the code can't show

- **Status:** Accepted
- **Date:** 2026-12-06

## Context

**Name speakers in Zoom calls (Beta)** (#255) and **Name speakers in Slack huddles (Beta)** (#256) put a participant's name on lines that would say **Meeting Participants**. Earshot Notes reads who is speaking from the app's window through the macOS Accessibility API. Neither app has a local API for this. The developer can't test real calls, so both settings are betas. The Zoom structure comes from one open-source report for Zoom 7.1.9. The Slack structure comes from one probe of a huddle in Slack 4.53.292.

Each entry names the file and the line of code it is about. When you change that code, update or remove its entry here.

## Decisions

### `src-tauri/src/speakers/zoom.rs`

- `pub const MEETING_WINDOW: &str = "zm.meeting.window.main";`: Zoom names its meeting window with this identifier. Only this window is read, so a chat window or the home window can't name anyone.
- `fn tile(description: &str) -> Option<Tile>`: A video tile's description is the name, then states such as "Video off" and "active speaker", split by ", ". The states are read from the end, so a name with a comma in it, such as "Stone, Ava", stays whole. A description that doesn't end in a known state isn't a tile.
- `let shared: BTreeSet<String> = counts`: The same person can show in two tiles, for example in Speaker view, so Zoom tiles with the same name count as one person. Two rows with the same name in the Participants list are two people, so that name gives no name.

### `src-tauri/src/speakers/tiles.rs`

- `.filter(|tile| tile.active && !tile.muted)`: Zoom can mark a muted person as the active speaker for a moment. A muted person can't be the voice Earshot Notes hears, so that mark is ignored.
- `0 => match (me, everyone.len()) {`: Zoom marks no active speaker when only 2 people are in the call. Then every voice from the call is the other person, but only once Earshot Notes knows which tile is you. In Zoom, "(me)" shows only while the Participants list is open, so 2-person calls get names only then. Slack always marks your own tile.

### `src-tauri/src/speakers/slack.rs`

- `pub const HUDDLE_CLASS: &str = "p-view_contents--huddle";`: Slack is an Electron app, so its window is a web page. The tiles have no useful role or identifier, but their HTML classes do. Earshot Notes reads only the huddle area, so a channel or a message can't name anyone.
- `Some(seen) => seen.active |= active,`: Each tile shows twice in Slack's accessibility tree, once under its row and once under its column. Tiles with the same user ID are one person.
- `let shared: BTreeSet<String> = ids_by_name`: Two people with different user IDs can have the same name. That name gives no name.
- `.any(|node| node.has_class(SHARED_SCREEN_CLASS))`: A shared screen at full size hides the tiles. That isn't a broken window, so it gives no name and logs nothing.

### `src-tauri/src/speakers/mod.rs`

- `.filter(|app| (self.enabled)(*app))`: Each app's setting is checked before anything else, so with a setting off Earshot Notes never reads that app.
- `_ => names.record(meeting_id, at_ms, Speaking::Unclear),`: When Zoom and Slack both show a call, Earshot Notes can't tell which one it hears, so it gives no name.
- `if !self.logged.insert((meeting_id, app, reason.clone())) {`: A window Earshot Notes can't read is logged once for each meeting, app, and reason, not once a second. The log line holds no names.
- `fn tree_ready(&mut self, app: CallApp) -> bool {`: Slack builds its accessibility tree only when an app asks for it through `AXManualAccessibility`, and the tree makes Slack slower. Earshot Notes turns it on only while it records, the setting is on, and Slack holds the microphone, which means a huddle runs. It waits one tick before the first read, so the tree has time to fill. It turns the tree off when any of those stops. When the tree was already on, for example for a screen reader, Earshot Notes never turns it off.
- `let turned_on =`: **Copy Slack window details** turns the tree on for one read, then turns it off again, unless it was already on.

### `src-tauri/src/speakers/timeline.rs`

- `pub const LAG_MS: i64 = 1200;`: Zoom marks a speaker about 1.2 seconds after they start to talk. A reading is moved back by this much to line up with the audio. The lag of Slack's speaker mark isn't measured yet, so Slack uses the same value.
- `pub const HOLD_MS: i64 = 1500;`: Each reading covers 1.5 seconds. Readings come once a second, so the covered times overlap and leave no gaps.
- `Mark::Name(name) if most * 2 > duration && others_small`: A line gets a name only when that name covers more than half of the line, and every other name, crosstalk, or you covers less than a fifth. A wrong name is worse than no name.

### `src-tauri/src/speakers/redact.rs`

- `fn placeholder(&mut self, text: &str) -> String`: Unknown text becomes **Text 1**, **Text 2**, and so on, and the same text gets the same number in one copy. That shows which tile and which row of the Participants list are the same person. A hash would look safer, but anyone with a list of likely names could reverse it.
- `fn known(part: &str) -> bool`: The redaction keeps only phrases the parser also knows. When a bug report shows a new Zoom or Slack phrase as a placeholder, add the phrase to the lists in `zoom.rs` or `INTERFACE_PHRASES`. Then the parser reads it, and the next copy shows it.
- `fn ids(&mut self, identifier: &str) -> String`: Slack's HTML ids hold user and channel IDs, which point to real people. They become **ID1**, **ID2**, and so on. The rest of the id and the HTML classes stay, because Slack writes them, not people, and they show the structure.
