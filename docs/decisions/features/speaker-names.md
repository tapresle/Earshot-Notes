# Speaker names

## Notes

**Name speakers in Zoom calls** (#255) and **Name speakers in Slack huddles** (#256) put the name of a participant on lines that would say **Meeting Participants**. Earshot Notes reads who speaks from the window of the call app, through the macOS Accessibility API. Neither app has a local API for this. The developer cannot test real calls. Both settings are off by default, and the release notes list their limits. The structure of the Zoom window comes from one open-source report for Zoom 7.1.9. The structure of the Slack window comes from one check of a huddle in Slack 4.53.292.

### `src-tauri/src/speakers/zoom.rs`

- Zoom gives its meeting window this identifier. Earshot Notes reads only this window. So a chat window or the home window cannot give anyone a name.
  Code: `pub const MEETING_WINDOW: &str = "zm.meeting.window.main";`
- The description of a video tile starts with the name. States such as "Video off" and "active speaker" come after it, split by ", ". Earshot Notes reads the states from the end. So a name with a comma in it, such as "Stone, Ava", stays whole. If a description does not end with a known state, it is not a tile.
  Code: `fn tile(description: &str) -> Option<Tile>`
- The same person can show in two tiles, for example in Speaker view. So Zoom tiles with the same name count as one person. But two rows with the same name in the Participants list are two people. So Earshot Notes does not use that name.
  Code: `let shared: BTreeSet<String> = counts`
- Newer versions of Zoom can leave out the "active speaker" state. Then Earshot Notes looks at the order of the tiles. "active speaker" always comes first when Zoom gives it.
  Code: `let Some(name) = last else {`
- Earshot Notes uses the order only in these two views, because only these were checked. In another view, the last tile can mean nothing. Then each line would get a wrong name.
  Code: `pub const GALLERY_VIEWS: &[&str] = &["Gallery", "Side-by-side: Gallery"];`
- When the live transcript of Zoom is open, its newest row starts with the name of a speaker. If that name is not the name from the tile order, Earshot Notes gives no name. It reads no other text from the row, and it keeps nothing. Zoom fills only the rows on the screen. So when the newest row is empty, Earshot Notes does not use the transcript.
  Code: `if transcript.is_some_and(|shown| shown != name) {`

### `src-tauri/src/speakers/tile_order.rs`

- Zoom moves the tile of the person who speaks to the end. Zoom does not document this. It comes from one report of a real call on 2026-12-11: 8 of 8 speaker changes matched the live transcript of Zoom. A Zoom update can change it.
  Code: `pub struct TileOrder {`
- A tile moved to the end only if all the other tiles kept their order, and the same number of people is in the call. So a person who joins or leaves does not become the speaker. If two tiles move between two readings, Earshot Notes gives no name until the next move.
  Code: `&& before.iter().filter(|name| *name != last).eq(rest)`
- When one person does most of the talking, their tile never moves. But the transcript of Zoom can show the same name as the last tile. Two signals then agree, so Earshot Notes uses that name at once, without a move.
  Code: `let confirmed = names.last().map(String::as_str) == transcript;`
- With 2 tiles, a move to the front and a move to the end look the same. So Earshot Notes needs at least 3 tiles to see a move.
  Code: `const FEWEST_TILES: usize = 3;`
- Zoom builds the tiles again when the view changes, for example when a screen share ends. So Earshot Notes forgets the order then.
  Code: `if view.is_none() || view != self.view {`
- If Zoom gives "active speaker" one time in a view, this version of Zoom supports it. Then a reading without it means that nobody speaks. So Earshot Notes stops using the order in that view.
  Code: `self.marks_seen |= tiles.iter().any(|tile| tile.active);`

### `src-tauri/src/speakers/tiles.rs`

- Zoom can mark a muted person as the active speaker for a moment. A muted person cannot be the voice that Earshot Notes hears. So Earshot Notes ignores that mark.
  Code: `.filter(|tile| tile.active && !tile.muted)`
- When only 2 people are in a Zoom call, Zoom marks no active speaker. Then every voice from the call is the other person. But Earshot Notes must first know which tile is you. Zoom shows "(me)" only while the Participants list is open. So calls with 2 people get names only then. Slack always marks your own tile.
  Code: `0 => match (me, everyone.len()) {`

### `src-tauri/src/speakers/slack.rs`

- Slack is an Electron app, so its window is a web page. The tiles have no useful role or identifier, but their HTML classes do. Earshot Notes reads only the area of the huddle. So a channel or a message cannot give anyone a name.
  Code: `pub const HUDDLE_CLASS: &str = "p-view_contents--huddle";`
- Each tile shows two times in the accessibility tree of Slack: one time under its row, and one time under its column. Tiles with the same user ID are one person.
  Code: `Some(seen) => seen.active |= active,`
- Two people with different user IDs can have the same name. Earshot Notes does not use that name.
  Code: `let shared: BTreeSet<String> = ids_by_name`
- A shared screen at full size hides the tiles. The window is not broken. So Earshot Notes gives no name, and writes nothing to the log.
  Code: `.any(|node| node.has_class(SHARED_SCREEN_CLASS))`

### `src-tauri/src/speakers/poller.rs`

- Earshot Notes checks the setting for each app before it does anything else. So when a setting is off, Earshot Notes never reads that app.
  Code: `.filter(|app| (self.enabled)(*app))`
- When Zoom and Slack both show a call, Earshot Notes cannot tell which one it hears. So it gives no name.
  Code: `_ => names.record(meeting_id, at_ms, Speaking::Unclear),`
- When Earshot Notes cannot read a window, it writes this to the log one time for each meeting, app, and reason. It does not write it again each second. The line in the log holds no names.
  Code: `if !self.logged.insert((meeting_id, app, reason.clone())) {`
- Slack makes its accessibility tree only when an app asks for it through `AXManualAccessibility`. The tree makes Slack slower. So Earshot Notes turns the tree on only while all of these are true: it records, the setting is on, and Slack holds the microphone. When Slack holds the microphone, a huddle runs. It waits one tick before the first read, so the tree has time to fill. When one of those stops, it turns the tree off. If the tree was already on, for example for a screen reader, Earshot Notes never turns it off.
  Code: `fn tree_ready(&mut self, app: CallApp) -> bool {`

### `src-tauri/src/speakers/details.rs`

- **Copy Slack window details** turns the tree on for one read, then turns it off again. If the tree was already on, it stays on.
  Code: `let turned_on =`

### `src-tauri/src/speakers/timeline.rs`

- Zoom marks a speaker about 1.2 seconds after they start to talk. So Earshot Notes moves each reading 1.2 seconds back, to match the audio. Nobody has measured this delay for Slack or for the order of the Zoom tiles yet, so they use the same value.
  Code: `pub const LAG_MS: i64 = 1200;`
- Each reading covers 1.5 seconds. Readings come one time each second. So the times that they cover overlap, and there are no gaps.
  Code: `pub const HOLD_MS: i64 = 1500;`
- A line gets a name only when that name covers more than half of the line. Also, every other name, people who talk at the same time, and you must each cover less than a fifth. A wrong name is worse than no name.
  Code: `Mark::Name(name) if most * 2 > duration && others_small`

### `src-tauri/src/speakers/redact.rs`

- Text that Earshot Notes does not know becomes **Text 1**, **Text 2**, and so on. In one copy, the same text always gets the same number. That shows which tile and which row of the Participants list are the same person. A hash would look safer. But a person with a list of probable names could find the name from the hash.
  Code: `fn placeholder(&mut self, text: &str) -> String`
- The redaction keeps only the phrases that the parser also knows. A bug report can show a new Zoom or Slack phrase as a placeholder. Then add the phrase to the lists in `zoom.rs` or to `INTERFACE_PHRASES`. The parser then reads it, and the next copy shows it.
  Code: `fn known(part: &str) -> bool`
- The HTML IDs of Slack hold user IDs and channel IDs, which point to real people. They become **ID1**, **ID2**, and so on. The HTML classes come from the same Slack code, so they can hold these IDs too. The Accessibility identifier can hold them too. Each class and the identifier go through the same replacement. In one copy, the same ID gets the same number in all three places. The other text in these fields stays. Slack writes it, not people, and it shows the structure.
  Code: `fn ids(&mut self, identifier: &str) -> String`

## Changes

- 2026-12-16: Merged from `20261202-speaker-names-notes.md`.
