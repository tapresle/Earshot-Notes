# Recording overlay

## Notes

While a meeting records, Earshot Notes shows a small floating overlay at the edge of the screen (#331). It draws one live waveform. Each bar shows the louder of **Me** and **Meeting Participants**. The overlay is a second window, `overlay.html`. **Show recording overlay** in **Settings** turns it off.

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
  Code: `window.set_position(LogicalPosition::new(point.x, point.y))`
- The overlay finds its place again each time it shows, because screens can change between meetings. When it places itself, macOS sends a move event. That move is not a drag, so Earshot Notes does not save it. Otherwise the default position would become a saved position.
  Code: `if *overlay.placed() == Some(position) {`
- A move event carries the scale of the screen at the time of the move, and the scale can change before the event arrives. So the handler reads the position and the scale of the window again, at the same time.
  Code: `.outer_position()`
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

- macOS sends many move events during one drag. The saver waits until no move comes for 500 ms, then writes the last position. So one drag writes the setting one time.
  Code: `pub fn save_when_still(`

### `src-tauri/src/overlay/placement.rs`

- A saved position counts only when the middle of the overlay is on a connected screen. A position on a screen that is now gone, or mostly off the edge, goes back to the right edge of the main screen.
  Code: `fn is_on_a_screen(position: Point, overlay: Size, screens: &[Rect]) -> bool {`

### `src-tauri/src/recording/levels.rs`

- The pipeline sends the loudness of each source 20 times a second, not one event for each audio frame. 20 a second is enough for a smooth waveform, and it keeps the event traffic small.
  Code: `pub const LEVELS_PER_SECOND: usize = 20;`
- The level is the raw root mean square of the 16 kHz audio. The chunker has `rms / threshold`, but that value falls to zero between words, so the waveform would stop while a person still talks.
  Code: `levels.push((self.sum_of_squares / INTERVAL_SAMPLES as f32).sqrt());`

### `src/features/overlay/levels.ts`

- People hear loudness on a log scale. So a bar shows the level in decibels, from -60 dB (smallest) to -10 dB (full). A linear scale would show quiet speech as almost nothing.
  Code: `const decibels = 20 * Math.log10(rms);`
- The overlay draws one waveform, so each bar shows the louder source. The two sources send their levels at different moments. So a source's level waits until that source sends its next level. Then the bar shows the louder of the waiting levels. Each source sends 20 levels a second, so the waveform moves 20 bars a second, also when only one source sends.
  Code: `return { bars: [...wave.bars.slice(1), loudest(wave.waiting)], waiting: { [source]: rms } };`
- Silence still shows a short bar. An empty overlay looks like it is broken.
  Code: `export const MIN_HEIGHT = 0.12;`

### `src/features/overlay/Overlay.tsx`

- A source sends levels only while audio arrives. If both devices go away, the bars would stop on their last values and still look like sound. So the bars fall to silence when no level comes for 300 ms. When only one source stops, the other source moves the waveform.
  Code: `export const SILENT_AFTER_MS = 300;`
- One button both opens Earshot Notes and moves the overlay. A press that moves 3 pixels or more starts a drag, and the click after it does nothing. A smaller movement is a click, because a hand moves a little during a click.
  Code: `const DRAG_DISTANCE = 3;`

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

On first use, the overlay is at the right edge of the main screen, at the vertical center. You can drag it, and Earshot Notes saves the position after the drag. When the middle of a saved position is on no connected screen, the overlay goes back to the right edge.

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

## Changes

- 2026-12-15: Added "Window type for the recording overlay".
- 2026-12-15: Added "Where the recording overlay starts".
- 2026-12-15: Added "What the recording overlay promises about screen sharing".
- 2026-12-15: Added "Recording overlay setting default".
- 2026-12-17: Added "Waveforms in the recording overlay".
