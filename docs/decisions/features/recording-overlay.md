# Recording overlay

## Notes

While a meeting records, Earshot Notes shows a small floating overlay at the edge of the screen (#331). It draws one live waveform. Each bar shows the louder of **Me** and **Meeting Participants**. While the mouse is over the overlay, two buttons show above the waveform: **Mark important moment**, and **Mute your microphone** under it. A **Stop recording** button shows below the waveform (#332, #333, #395). While mute is on, the mute button stays, with a red microphone. The overlay is a second window, `overlay.html`. **Show recording overlay** in **Settings** turns it off.

### `src-tauri/src/overlay/panel.rs`

- The overlay is an `NSPanel` from `tauri-nspanel`. A normal window cannot show over a full-screen app. A panel can, with these collection behaviors.
  Code: `.full_screen_auxiliary()`
- The panel can never become the key window. So a click on it does not take the keyboard from the call app.
  Code: `can_become_key_window: false,`
- A window that is not the key window ignores the first click by default. So the overlay accepts the first click, and one click opens Earshot Notes.
  Code: `.accept_first_mouse(true)`
- The builder of `tauri-nspanel` has `no_activate`, which changes the activation policy of the app while it builds the panel. Earshot Notes does not use it. A change of the activation policy makes the Dock icon and the whole menu bar jump. The overlay starts hidden and not focused, so it takes no focus anyway.
  Code: `.focused(false)`
- `contentProtected` hides the overlay from older capture tools only. On macOS 15.4 and later, ScreenCaptureKit can still capture it. So the app and the docs never say that a screen share hides the overlay.
  Code: `.content_protected(true)`

### `src-tauri/src/overlay/screens.rs`

- A move event carries the scale of the screen at the time of the move, and the scale can change before the event arrives. So the handler reads the position and the scale of the window again, at the same time.
  Code: `.outer_position()`

### `src-tauri/src/overlay/window.rs`

- Earshot Notes hides the overlay when a recording stops, and never closes it. A panel shows again fast. Also, `tauri-nspanel` has a known problem when the last panel closes.
  Code: `panel.hide();`
- macOS gives each screen in pixels at its own scale, so a Retina screen and a 1x screen do not share one pixel space. The overlay works in points, which all screens share. It saves, sets, and checks its position in points.
  Code: `set_origin(window, shape::window_origin(point))`
- The overlay finds its place again each time it shows, because screens can change between meetings. When it places itself, macOS sends a move event. That move is not a drag, so Earshot Notes does not save it. Otherwise the default position would become a saved position.
  Code: `if *overlay.placed() == Some(anchor) {`
- The move to a side is not a drag, so Earshot Notes records the new place before the move. Then the move event that macOS sends for it is not sent to the saver again. If the move fails, the old place comes back.
  Code: `let before = overlay.placed().replace(snapped);`
- WebKit follows the mouse only while its window is the key window, and the overlay never is. So CSS `:hover` never works in the overlay. A native tracking area that is always active tells Rust when the mouse enters and leaves. Rust sends `overlay:hover` only when the pointer enters a visible control or leaves the panel. `tauri-nspanel` has its own mouse tracking, but its callbacks come through a new window delegate. That delegate replaces the delegate of Tauri, and Tauri then sends no `Moved` events, so drags would stop being saved.
  Code: `macos_audio::track_hover(window.ns_window()?, move |inside| {`
- The panel always measures 34 by 154 points. The saved position refers to the waveform. Subtracting 80 points from the saved vertical position keeps the waveform in the same place, even for positions saved before the fixed panel.
  Code: `let anchor = shape::anchor(origin);`
- When the pointer enters a hidden button area, the panel passes clicks to the window underneath. Once the buttons appear, the whole panel stays active so you can cross the gaps to reach them.
  Code: `panel.setIgnoresMouseEvents(inside && !hovered);`
- Hiding the panel can prevent the mouse exit event. Resetting the controls and mouse handling on hide keeps the next recording from inheriting hover or ignoring clicks.
  Code: `let previous = std::mem::take(&mut *self.controls());`
- If the overlay can't be built, Earshot Notes logs the error and runs without it. The overlay is not needed to record.
  Code: `pub fn create(app: &AppHandle) {`

### `src-tauri/src/overlay.rs`

- A start and a stop can come from different threads at almost the same time, for example from the menu bar and from the end of a call. Each decision to show or hide gets a number before it reads the recording state. The main thread applies a decision only if no newer number exists, so the newest state always wins. The main thread does not read the recording or the database itself, because a recording that starts holds the recorder lock for up to a few seconds.
  Code: `&& overlay.show_decisions.is_newest(decision)`
- Levels go to the overlay only while it shows. A hidden or turned-off overlay costs no events.
  Code: `if !shown {`
- A mute comes from a background thread. The main thread updates which controls can start hover, so a muted microphone remains clickable when the pointer returns.
  Code: `overlay.mute_on_main_thread(muted);`

### `src-tauri/src/overlay/shape.rs`

- AppKit measures the pointer from the bottom of the panel. The waveform starts 40 points up, and the microphone starts 80 points up. Only visible controls can start hover.
  Code: `pub fn accepts_pointer(self, y_from_bottom: f64) -> bool {`
- The room for each button is the 6 px gap and the 34 px button in `src/styles/overlay.css`. Change them together. Two buttons fit above the waveform, and one fits below it.
  Code: `const ROOM_ABOVE: u32 = 2 * BUTTON_ROOM;`
- The entire panel stays inside the work area after a drag. The waveform stays at least 88 points from the top edge: the 8-point margin plus 80 points for two buttons and their gaps. It stays at least 48 points from the bottom edge. The middle of the panel is not the middle of the waveform. So the screen comes from the waveform, and the limits come from the panel.
  Code: `pub fn snap_to_side(point: Point, margin: u32, screens: &[Screen]) -> Point {`
- Placing the overlay also moves it to a side. A position from an older version can be at the top or the bottom, away from a side, or too close to the top or the bottom. The next show moves it to the nearer side, with room for the buttons.
  Code: `placement::place(saved, WAVEFORM, margin, screens),`

### `src-tauri/src/overlay/saver.rs`

- macOS sends many move events during one drag. The saver waits until no move comes for 500 ms, then gives the last position to the window code. A mouse that holds still during a drag sends no move events, so the saver also waits while the mouse button is down. So one drag moves the overlay to a side one time and writes the setting one time.
  Code: `pub fn save_when_still(`

### `src-tauri/src/overlay/placement.rs`

- A saved position counts only when the middle of the overlay is on a connected screen. A position on a screen that is now gone, or mostly off the edge, goes back to the right edge of the main screen.
  Code: `fn is_on_a_screen(position: Point, overlay: Size, screens: &[Rect]) -> bool {`
- After a drag, the overlay moves to the nearer side, left or right, of the work area of its screen. When both sides are equally near, it goes to the right, the same side as the default. The work area leaves out the menu bar and the Dock, so the overlay never goes under them. Earshot Notes finds the screen from its whole frame, not its work area. So an overlay that you drop on the menu bar or the Dock still finds its screen, and moves inside the work area. The overlay keeps its height, and stays the margin away from the side. Near the top or the bottom, it moves only as far as it must to stay inside the margin there too. When the middle of the waveform is on no screen, the overlay stays where it is, and the next show puts it back on a screen.
  Code: `pub fn move_to_side(`

### `src-tauri/crates/macos-audio/native/hover.m`

- A panel that ignores mouse events can miss the pointer moving from an empty row onto the waveform. Only while the pointer is in a hidden row, the tracker checks again after one sixtieth of a second. It stops when the pointer leaves, the panel hides, or a visible control accepts the pointer.
  Code: `if (inside && window.ignoresMouseEvents && !self.checking) {`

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
- The menu bar says when the microphone is muted. A mute changes only that line, so the tray keeps the status it shows, and a reason that a side is missing stays.
  Code: `let status = tray.shown.clone().with_mute(muted);`
- The menu bar changes its text on the main thread and waits for it. The main thread can wait for the recorder lock, so the menu bar never updates under that lock. It updates after. It reads the mute from the recorder after it takes its own lock, so the last update always shows the current mute.
  Code: `let muted = app.state::<Arc<Recorder>>().muted();`

### `src-tauri/src/recording/pipeline.rs`

- A mute replaces each block of microphone audio with silence of the same length. The silence goes to the kept audio, the level, and the chunker, so transcript times after an unmute stay exact. Earshot Notes never changes the volume of the system input, so the call app still hears you.
  Code: `let samples = &*mute::heard(samples, self.pipeline.mute.is_on());`

### `src-tauri/src/recording.rs`

- A mute is announced while the recorder lock is held. A stop needs that lock first, so the `muted: false` of a stop always comes after the last mute. Otherwise a late mute could show a pressed mute button in the next recording.
  Code: `announce(active.meeting_id);`

### `src-tauri/src/recording/start.rs`

- Only the **Me** pipeline reads the mute. **Meeting Participants** keeps recording.
  Code: `Source::Me => self.mute.clone(),`
- Each recording gets a new mute switch, so a new recording always starts unmuted.
  Code: `mute: Mute::default(),`

### `src-tauri/src/commands/overlay.rs`

- The overlay is the only place to turn mute off. So turning off **Show recording overlay** turns mute off too. Otherwise the microphone could stay muted with no button to unmute it.
  Code: `recording::unmute(&app);`

### `src-tauri/src/commands/recording.rs`

- A stop sends `recording:muted` with `muted: false`. So the overlay and the main window forget the mute when the recording ends.
  Code: `announce_mute(app, meeting_id, false);`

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
- The waveform button opens Earshot Notes, the mark button marks the moment, the mute button turns mute on and off, and the stop button stops the recording. A press on any of them can also move the overlay. A press that moves 3 pixels or more starts a drag, and the click after it does nothing. A smaller movement is a click, because a hand moves a little during a click.
  Code: `const DRAG_DISTANCE = 3;`
- The mute button shows above the waveform while the mouse is over the overlay or while muted. The stop button shows below the waveform only while the mouse is over the overlay.
  Code: `{(hovered || muted) && <MuteButton muted={muted} disabled={muting} onClick={toggleMuteUnlessDragged} />}`
- The mark button stays for 2 seconds after a mark, also when the mouse leaves. A check in a filled bookmark means that the mark is saved. An exclamation mark means that it is not saved. So the answer does not depend on color, and a mark that failed never looks like one that worked. When the mouse leaves, a click on the bookmark goes to the app below it, as for all hidden rows. To mark again, move the mouse over the waveform first.
  Code: `{(hovered || outcome) && <MarkButton`
- The stop button turns off while its stop runs, so a second click sends no second stop. A stop that fails writes to the console and turns the button on again, so you can try again. A stop needs no confirmation, because a dialog would take focus from the call.
  Code: `.finally(() => setStopping(false));`
- The mute button works the same way: it turns off while its request runs, and a request that fails writes to the console. The button changes only when `recording:muted` arrives, so it never shows a mute that did not happen.
  Code: `.finally(() => setMuting(false));`

### `src/features/recording/useRecordingMuted.ts`

- The overlay and the main window read the mute once when they open, and then follow `recording:muted`. The read can answer after an event, so a late read never replaces the mute from an event.
  Code: `if (!heardMute && !cancelled) setMuted(current);`

### `src/styles/overlay.css`

- The overlay has one fixed row per control. Hiding a button leaves its row empty, so the waveform never moves.
  Code: `grid-template-rows: repeat(4, 34px);`

### `src/styles/theme.css`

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

On first use, the overlay is at the right edge of the main screen, at the vertical center. You can drag it. When you release it, it moves to the nearer side, left or right, of its screen and keeps its height. If you release it exactly halfway, it moves to the right. Earshot Notes then saves that position. If the center of the saved waveform falls outside all connected screens, the overlay returns to the right edge of the main screen.

Each time the overlay appears, Earshot Notes moves it to the nearer side of the work area and reserves space for all three buttons. The waveform stays at least 88 points from the top edge and 48 points from the bottom edge: 40 points for each button and its gap, plus an 8-point margin. This also moves older saved positions from the top or the bottom to a side, and inward if they leave too little room.

#### Why

The right edge is out of the way of most call windows. The overlay stands upright, so at the top or the bottom it could cover the controls of a call. On the left or the right, it stays out of the way. A saved position can point at a screen that is gone, so the overlay needs a default that is always on a screen.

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

When you move the pointer over the overlay, **Mark important moment** and **Mute your microphone** appear above the waveform, and **Stop recording** appears below it (#332, #333, #395). The mark button is above the mute button. A wrong click there can only mute you, but beside the stop button it could end the recording. The panel reserves 80 points above the waveform and 40 points below it, even at the edges of the screen. The waveform stays in place. When the pointer leaves, the stop button disappears. The mark button stays for 2 seconds after a mark, to show the result. The mute button stays visible only if the microphone is muted.

A native tracking area in `macos-audio` tells Rust when the pointer enters and leaves. The panel keeps its size, and Rust tells the window to show or hide the buttons.

#### Options

- **A button that always shows, beside the waveform.** It needs no mouse tracking. But the overlay is always larger, and the owner wants the overlay to stay small.
- **A button that shows on hover, with CSS `:hover`.** It needs no native code. But WebKit follows the mouse only in the key window, and the panel is never the key window, so the hover never comes.
- **A button that shows on hover, with the mouse tracking of `tauri-nspanel`.** It needs no new native code. But its event handler replaces the window delegate of Tauri. Tauri then sends no `Moved` events, so drags stop being saved.
- **A button that shows on hover, with a native tracking area of its own.** It needs a small Objective-C file. It works while the panel is not the key window, and it keeps the window delegate of Tauri.

#### Why

The owner chose a button on hover on 2026-12-18, so the overlay stays small. Only a native tracking area of its own reports the mouse in a panel that is never the key window and keeps drags working.

### How mute works in the recording overlay

#### Decision

Use the overlay to mute or unmute **Me** in Earshot Notes (#333). While muted, the microphone icon stays red, and the menu bar and main window show the mute status as text. Each recording starts unmuted. Turning off **Show recording overlay** also unmutes the microphone so you never need a hidden button to unmute it.

#### Options

- **Mute the system input.** This would mute your microphone in the call app too.
- **Stop capturing the microphone.** This would leave gaps in saved audio and put later speech out of sync with **Meeting Participants**.
- **Replace microphone audio with silence of the same length.** This keeps both tracks in sync without changing what the call app hears.

#### Why

Earshot Notes substitutes silence before it saves audio, measures levels, or sends speech for transcription. **Meeting Participants** continues recording, and the call app still hears you. The menu bar and main window show when you are muted so you can spot a forgotten mute without adding a second set of controls.

## Changes

- 2026-12-15: Added "Window type for the recording overlay".
- 2026-12-15: Added "Where the recording overlay starts".
- 2026-12-15: Added "What the recording overlay promises about screen sharing".
- 2026-12-15: Added "Recording overlay setting default".
- 2026-12-17: Added "Waveforms in the recording overlay".
- 2026-12-17: Changed "Where the recording overlay starts": the overlay moves to the nearest edge of its screen after a drag.
- 2026-12-18: Added "How the recording overlay shows its stop button".
- 2026-12-19: Changed "Where the recording overlay starts": each time the overlay appears, it moves to an edge with room for both buttons.
- 2026-12-19: Changed "How the recording overlay shows its stop button": stop stays below the waveform on hover, even at the bottom edge, because mute needs the space above it.
- 2026-12-19: Added "How mute works in the recording overlay".
- 2026-12-24: Changed "Where the recording overlay starts": the waveform sits 88 points from the top edge, to make room for the mark button.
- 2026-12-24: Changed "How the recording overlay shows its stop button": the mark button goes above mute, where a wrong click cannot stop the recording.
- 2026-12-25: Changed "Where the recording overlay starts": after a drag, the overlay moves to the left or right side only. Before, it could also stay at the top or bottom edge.
