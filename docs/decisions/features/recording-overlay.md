# Recording overlay

## Notes

While a meeting records, Earshot Notes shows a small floating overlay at the edge of the screen (#331). It draws one live waveform. Each bar shows the louder of **Me** and **Meeting Participants**. While the mouse is over the overlay, a **Stop recording** button shows below the waveform (#332). The overlay is a second window, `overlay.html`. **Show recording overlay** in **Settings** turns it off.

### `src-tauri/src/overlay/window.rs`

- The overlay is an `NSPanel` from `tauri-nspanel`. A normal window cannot show over a full-screen app. A panel can, with these collection behaviors.
  Code: `.full_screen_auxiliary()`
- The panel can never become the key window. So a click on it does not take the keyboard from the call app.
  Code: `can_become_key_window: false,`
- A window that is not the key window ignores the first click by default. So the overlay accepts the first click, and one click opens Earshot Notes.
  Code: `.accept_first_mouse(true)`
- The builder of `tauri-nspanel` has `no_activate`, which changes the activation policy of the app while it builds the panel. Earshot Notes does not use it. A change of the activation policy makes the Dock icon and the whole menu bar jump. The overlay starts hidden and not focused, so it takes no focus anyway.
  Code: `.focused(false)`
- Earshot Notes hides the overlay when a recording stops, and never closes it. A panel shows again fast. Also, `tauri-nspanel` has a known problem when the last panel closes.
  Code: `Ok(panel) => panel.hide(),`
- macOS gives each screen in pixels at its own scale, so a Retina screen and a 1x screen do not share one pixel space. The overlay works in points, which all screens share. It saves, sets, and checks its position in points.
  Code: `set_origin(window, self.window_origin(point))`
- The overlay finds its place again each time it shows, because screens can change between meetings. When it places itself, macOS sends a move event. That move is not a drag, so Earshot Notes does not save it. Otherwise the default position would become a saved position.
  Code: `if *overlay.placed() == Some(anchor) {`
- A move event carries the scale of the screen at the time of the move, and the scale can change before the event arrives. So the handler reads the position and the scale of the window again, at the same time.
  Code: `.outer_position()`
- The move to an edge is not a drag, so Earshot Notes records the new place before the move. Then the move event that macOS sends for it is not sent to the saver again. If the move fails, the old place comes back.
  Code: `let before = overlay.placed().replace(snapped);`
- WebKit follows the mouse only while its window is the key window, and the overlay never is. So CSS `:hover` never works in the overlay. A native tracking area that is always active tells Rust when the mouse enters and leaves. Rust then resizes the panel and sends `overlay:hover` to the overlay window. `tauri-nspanel` has its own mouse tracking, but its callbacks come through a new window delegate. That delegate replaces the delegate of Tauri, and Tauri then sends no `Moved` events, so drags would stop being saved.
  Code: `macos_audio::track_hover(window.ns_window()?, move |inside| {`
- The saved position, the placed position, and the position that the saver gets are always the position of the waveform square, the anchor. When the overlay grows up, the window moves up, but the anchor stays. `Overlay::anchor` and `Overlay::window_origin` change between the two. So a drag while the stop button shows still saves where the waveform is.
  Code: `fn anchor(&self, window_origin: Point) -> Point {`
- The room for the stop button is the 6 px gap and the 34 px button in `src/styles.css`. Change them together.
  Code: `const STOP_BUTTON_ROOM: u32 = 40;`
- Tauri resizes with `setContentSize:`, which keeps the bottom-left corner in place. In the top-left coordinates of Tauri, a taller window so moves up. So the overlay sets the size first and the position second. The position then puts the top-left corner in the right place, both when it grows and when it shrinks.
  Code: `fn resize(window: &WebviewWindow, height: u32, origin: Point) -> tauri::Result<()> {`
- A resize sends a move event too. Tauri handles window events after the current callback ends, so the handler reads the final position. A grow or a shrink records the anchor before the window moves, so that move is not sent to the saver.
  Code: `*self.placed() = Some(anchor);`
- The page draws after the window resizes, so it must know beforehand which edge of the window stays in place. Each time the overlay is placed or moved to an edge, Rust tells the page whether the waveform sits at the top or the bottom. So on the first hover, the waveform already sits at the edge that does not move.
  Code: `send_hover(window.app_handle(), grow, false);`
- If a grow fails, the overlay goes back to 34 by 34 at the anchor, so the size and the grow state agree. A shrink clears the grow state and hides the button first, so a shrink that fails leaves no stale state. If it can't read the position, it uses the last anchor.
  Code: `.or_else(|error| self.placed().ok_or(error))?;`
- A drag can happen while the stop button shows. After the move to an edge, a grown overlay shrinks and grows again, so the button goes to the side that has room on the new edge.
  Code: `fn settle(&self, window: &WebviewWindow, anchor: Point, screens: &[placement::Screen]) {`
- The move to an edge after a drag runs on the main thread, the same thread as a grow and a shrink. If it ran on the saver thread, a grow or a shrink could happen between its read of the grow state and its move, and the overlay would end up 40 points off.
  Code: `fn snap_on_main_thread(app: &AppHandle, dropped: Point) -> Point {`
- The overlay shrinks before it hides. A window that hides under the mouse may never get the mouse exit, so the next recording would show the stop button and the tall window.
  Code: `&& let Err(error) = self.shrink(&window)`
- If the overlay can't be built, Earshot Notes logs the error and runs without it. The overlay is not needed to record.
  Code: `pub fn create(app: &App) {`
- `contentProtected` hides the overlay from older capture tools only. On macOS 15.4 and later, ScreenCaptureKit can still capture it. So the app and the docs never say that a screen share hides the overlay.
  Code: `.content_protected(true)`

### `src-tauri/src/overlay.rs`

- A start and a stop can come from different threads at almost the same time, for example from the menu bar and from the end of a call. Each decision to show or hide gets a number before it reads the recording state. The main thread applies a decision only if no newer number exists, so the newest state always wins. The main thread does not read the recording or the database itself, because a recording that starts holds the recorder lock for up to a few seconds.
  Code: `&& overlay.show_decisions.is_newest(decision)`
- Levels go to the overlay only while it shows. A hidden or turned-off overlay costs no events.
  Code: `if !shown {`

### `src-tauri/src/overlay/saver.rs`

- macOS sends many move events during one drag. The saver waits until no move comes for 500 ms, then gives the last position to the window code. A mouse that holds still during a drag sends no move events, so the saver also waits while the mouse button is down. So one drag moves the overlay to an edge one time and writes the setting one time.
  Code: `pub fn save_when_still(`

### `src-tauri/src/overlay/placement.rs`

- The overlay grows down for the stop button when the grown overlay still ends inside the work area of its screen. Otherwise it grows up, and the stop button shows above the waveform. When the overlay is on no screen, it grows down.
  Code: `pub fn grow_direction(`
- A saved position counts only when the middle of the overlay is on a connected screen. A position on a screen that is now gone, or mostly off the edge, goes back to the right edge of the main screen.
  Code: `fn is_on_a_screen(position: Point, overlay: Size, screens: &[Rect]) -> bool {`
- After a drag, the overlay moves to the nearest edge of the work area of its screen. The work area leaves out the menu bar and the Dock, so the overlay never goes under them. Earshot Notes finds the screen from its whole frame, not its work area. So an overlay that you drop on the menu bar or the Dock still finds its screen, and moves inside the work area. The overlay keeps its place along that edge, and stays the margin away from the edge. In a corner, it stays inside the margin on both sides. When the middle of the overlay is on no screen, the overlay stays where it is, and the next show puts it back on a screen.
  Code: `pub fn snap_to_edge(`

### `src-tauri/crates/macos-audio/native/hover.m`

- The function uses the window pointer only when it is the pointer of an open window. So any pointer is safe to pass, and the Rust function `track_hover` does not need to be `unsafe`.
  Code: `static NSWindow *open_window(void *pointer) {`
- A tracking area does not keep its owner. The content view keeps the tracker, so the tracker lives as long as the window. A second tracker on the same window would free the first while its tracking area still uses it, so a second call does nothing.
  Code: `objc_setAssociatedObject(view, &tracker_key, tracker, OBJC_ASSOCIATION_RETAIN_NONATOMIC);`

### `src-tauri/crates/macos-audio/src/app.rs`

- When tracking starts, the native side keeps the handler for the life of the window, so Rust never frees it. The overlay window lives as long as the app, so this is one small handler. When tracking does not start, Rust frees the handler at once.
  Code: `drop(unsafe { Box::from_raw(context) });`

### `src-tauri/src/tray.rs`

- The stop button on the overlay and **Stop recording** in the menu bar stop through the same function. It stops the recording, then shows the main window and opens the meeting that stopped. So transcription and the summary after a stop are the same for both.
  Code: `pub(crate) fn stop_and_open_meeting(app: &AppHandle) -> CommandResult<()> {`

### `src-tauri/src/recording/levels.rs`

- The pipeline sends the loudness of each source 5 times a second, not one event for each audio frame. At 20 a second, the waveform moved too fast to read. Each level is the loudness of 200 ms of audio, so a short pause between words shows as a lower bar.
  Code: `pub const LEVELS_PER_SECOND: usize = 5;`
- The sum of the squares is an `f64`. One level adds 3,200 squares, and an `f32` sum of that many values loses digits.
  Code: `self.sum_of_squares += f64::from(sample * sample);`
- The level is the raw root mean square of the 16 kHz audio. The chunker has `rms / threshold`, but that value falls to zero between words, so the waveform would stop while a person still talks.
  Code: `levels.push((self.sum_of_squares / INTERVAL_SAMPLES as f64).sqrt() as f32);`

### `src/features/overlay/levels.ts`

- People hear loudness on a log scale. So a bar shows the level in decibels, from -50 dB (smallest) to -10 dB (the loudest). A linear scale would show quiet speech as almost nothing. -50 dB is the quietest speech that the chunker accepts from call audio (`SYSTEM_MIN_SPEECH_RMS`). Anything quieter, such as the hiss of most microphones, shows as the smallest bar.
  Code: `const loudness = (20 * Math.log10(rms) - QUIETEST_DB) / (LOUDEST_DB - QUIETEST_DB);`
- The height is the square of the loudness. With a straight line, normal speech drew bars near the top. The square spreads normal speech across the middle of the bar.
  Code: `const LOUDNESS_CURVE = 2;`
- The scale ends at 90% of the height. A level at the loudest or above gets a random height from 80% to 100%. Loud speech reaches the loudest often, and runs of full bars side by side look like a flat block, not a waveform.
  Code: `if (loudness >= 1) return MAX_LOW + (MAX_HIGH - MAX_LOW) * random();`
- The wave stores the height of each bar, not its level. The random height is chosen one time, when the bar enters the wave. If the height came from the level at each draw, a loud bar would change height each time the wave moves.
  Code: `const height = barHeight(loudest(wave.waiting), random);`
- The overlay draws one waveform, so each bar shows the louder source. The two sources send their levels at different moments. So a source's level waits until that source sends its next level. Then the bar shows the louder of the waiting levels. Each source sends 5 levels a second, so the waveform moves 5 bars a second, also when only one source sends.
  Code: `return { bars: [...wave.bars.slice(1), height], waiting: { [source]: rms } };`
- Silence still shows a short bar. An empty overlay looks like it is broken.
  Code: `export const MIN_HEIGHT = 0.12;`

### `src/features/overlay/Overlay.tsx`

- A source sends levels only while audio arrives. If both devices go away, the bars would stop on their last values and still look like sound. So the bars fall to silence when no level comes for 600 ms. That is three times the 200 ms between levels, so one late level does not drop the bars. When only one source stops, the other source moves the waveform.
  Code: `export const SILENT_AFTER_MS = 600;`
- The waveform button opens Earshot Notes, and the stop button stops the recording. A press on either button can also move the overlay. A press that moves 3 pixels or more starts a drag, and the click after it does nothing. A smaller movement is a click, because a hand moves a little during a click.
  Code: `const DRAG_DISTANCE = 3;`
- The stop button shows where Rust says, below or above the waveform, in the order of the page. Rust knows the screen, so it decides the direction.
  Code: `{stopButton === "above" && stop}`
- The stop button turns off while its stop runs, so a second click sends no second stop. A stop that fails writes to the console and turns the button on again, so you can try again. A stop needs no confirmation, because a dialog would take focus from the call.
  Code: `.finally(() => setStopping(false));`
- The waveform stays at the edge of the window that does not move, which Rust gives in `waveformAt`. The page and the window change size at slightly different times, so otherwise the waveform could show 40 points off for a moment.
  Code: `setWaveformAtBottom(hover.waveformAt === "bottom");`

### `src/styles.css`

- The bars have their own color, `--overlay-bar`. It is the violet of the website and the app icon. The app accent is blue, and a change to it changes every control in the app.
  Code: `--overlay-bar: #6d28d9;`

### `src-tauri/src/lib.rs`

- A close request hides the main window and the Dock icon. A close request on the overlay does nothing. The overlay must only hide, and it must not hide the Dock icon.
  Code: `WindowEvent::CloseRequested { api, .. } if window.label() == overlay::LABEL => {`

## Decisions

### Window type for the recording overlay

#### Decision

The overlay is an `NSPanel` from [`tauri-nspanel`](https://github.com/ahkohd/tauri-nspanel) 2.1.1. It is a dependency for the macOS target only. It turns on the Tauri feature `macos-private-api`, which a transparent window needs anyway.

#### Options

- **A plain Tauri window that is always on top.** It needs no new dependency. But it can't show over a full-screen app, and a call is often full screen.
- **An `NSPanel` through `tauri-nspanel`.** It shows over full-screen apps and never takes focus from the meeting app. Its other dependencies were already in `Cargo.lock`, except the small macro crate `pastey`.

#### Why

The overlay must show during a full-screen call. Only the panel can do that.

### Where the recording overlay starts

#### Decision

On first use, the overlay is at the right edge of the main screen, at the vertical center. You can drag it. When you release it, it moves to the nearest edge of its screen, and Earshot Notes saves that position. When the middle of a saved position is on no connected screen, the overlay goes back to the right edge.

#### Why

The right edge is out of the way of most call windows. A saved position can point at a screen that is gone, so the overlay needs a default that is always on a screen.

### What the recording overlay promises about screen sharing

#### Decision

`contentProtected` is on. But the docs and the UI never say that a screen share or a screen recording hides the overlay.

#### Options

- **Promise that screen shares hide the overlay.** Older capture tools don't show a protected window. But on macOS 15.4 and later, ScreenCaptureKit can still capture it ([Apple Developer Forums](https://developer.apple.com/forums/thread/792152)). Earshot Notes needs macOS 26, so the promise would be false.
- **Turn on the protection, and promise nothing.** Some capture tools hide the overlay, and no user relies on it.

#### Why

A false promise can show a recording cue to the people in a call when the user thinks it is hidden.

### Recording overlay setting default

#### Decision

**Show recording overlay** in **Settings** is on by default. When it is off, the overlay doesn't show, and recording works the same.

#### Why

The overlay is a visible cue that a meeting records. A cue that is off by default helps no one who doesn't know about it.

### Waveforms in the recording overlay

#### Decision

The overlay draws one waveform. Each bar shows the louder of **Me** and **Meeting Participants**, so the waveform moves when you or the people on the call talk.

#### Options

- **One waveform for each source.** It shows which side Earshot Notes hears. But it needs a taller panel, and two waveforms are more to read at a glance.
- **One waveform that shows the louder source.** The panel is smaller, and one waveform is enough to show that the recording hears sound.

#### Why

The owner chose one waveform on 2026-12-17. The overlay is a cue that a meeting records, and one waveform is enough for that cue.

### How the recording overlay shows its stop button

#### Decision

The **Stop recording** button shows below the waveform only while the mouse is over the overlay (#332). When the work area has no room below, the overlay grows up, and the button shows above the waveform. A native tracking area in `macos-audio` tells Rust when the mouse enters and leaves. Rust then resizes the panel.

#### Options

- **A button that always shows, beside the waveform.** It needs no mouse tracking. But the overlay is always larger, and the owner wants the overlay to stay small.
- **A button that shows on hover, with CSS `:hover`.** It needs no native code. But WebKit follows the mouse only in the key window, and the panel is never the key window, so the hover never comes.
- **A button that shows on hover, with the mouse tracking of `tauri-nspanel`.** It needs no new native code. But its event handler replaces the window delegate of Tauri. Tauri then sends no `Moved` events, so drags stop being saved.
- **A button that shows on hover, with a native tracking area of its own.** It needs a small Objective-C file. It works while the panel is not the key window, and it keeps the window delegate of Tauri.

#### Why

The owner chose a button on hover on 2026-12-18, so the overlay stays small. Only a native tracking area of its own reports the mouse in a panel that is never the key window and keeps drags working.

## Changes

- 2026-12-15: Added "Window type for the recording overlay".
- 2026-12-15: Added "Where the recording overlay starts".
- 2026-12-15: Added "What the recording overlay promises about screen sharing".
- 2026-12-15: Added "Recording overlay setting default".
- 2026-12-17: Added "Waveforms in the recording overlay".
- 2026-12-17: Changed "Where the recording overlay starts": the overlay moves to the nearest edge of its screen after a drag.
- 2026-12-18: Added "How the recording overlay shows its stop button".
