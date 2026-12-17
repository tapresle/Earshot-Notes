# Recording overlay

## Notes

While a meeting records, Earshot Notes shows a small floating overlay at the edge of the screen (#331). It draws a live waveform for **Me** and one for **Meeting Participants**. The overlay is a second window, `overlay.html`. **Show recording overlay** in **Settings** turns it off.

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
  Code: `pub(super) fn hide(&self, app: &AppHandle) {`
- The overlay finds its place again each time it shows, because screens can change between meetings. When it places itself, macOS sends a move event. That move is not a drag, so Earshot Notes does not save it. Otherwise the default position would become a saved position.
  Code: `if *overlay.placed() == Some(position) {`
- `contentProtected` hides the overlay from older capture tools only. On macOS 15.4 and later, ScreenCaptureKit can still capture it. So the app and the docs never say that a screen share hides the overlay.
  Code: `.content_protected(true)`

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
- The levels go only to the overlay window. The main window does not use them.
  Code: `app.emit_to(LABEL, crate::events::RECORDING_LEVEL, level)`

### `src/features/overlay/levels.ts`

- People hear loudness on a log scale. So a bar shows the level in decibels, from -60 dB (smallest) to -10 dB (full). A linear scale would show quiet speech as almost nothing.
  Code: `const decibels = 20 * Math.log10(rms);`
- Silence still shows a short bar. An empty overlay looks like it is broken.
  Code: `export const MIN_HEIGHT = 0.12;`

### `src/features/overlay/Overlay.tsx`

- One button both opens Earshot Notes and moves the overlay. A press that moves 3 pixels or more starts a drag, and the click after it does nothing. A smaller movement is a click, because a hand moves a little during a click.
  Code: `const DRAG_DISTANCE = 3;`

### `src-tauri/src/lib.rs`

- A close request hides only the main window. Other windows, such as the overlay, do not hide the Dock icon.
  Code: `WindowEvent::CloseRequested { api, .. } if window.label() == window::MAIN => {`
