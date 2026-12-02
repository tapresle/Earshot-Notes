# Highlight video: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `video/audio.mjs`

- `File overview`: The music and sound effects, downloaded from Freesound on first use and checked against pinned SHA-256 checksums. They aren't committed.

### `video/make.mjs`

- `const TARGET_LUFS = -21.8;`: The soundtrack's loudness, set once by ear. A static gain reaches it, so regenerating a longer or busier video keeps the same level.

### `video/mix.mjs`

- `const STRETCH = 0.96;`: The track runs at 100 BPM. Slowed to 96 BPM, three of its beats fill one beat of the video's 128 BPM grid, so 3 track bars fill 4 video bars and every scene cut lands on a downbeat. To lengthen the video by 4 bars, add 3 bars of the track.
- `if (cue.name === "click") chain += ",highpass=f=250,lowpass=f=5000";`: Keeps the click's body and drops its single-sample spike, which made the mix peak.
- `filters.push('[mix]atrim=0:${DURATION},volume=${gainDb.toFixed(2)}dB[out]');`: A static gain, never loudnorm or a limiter: both made the loud parts sound gritty.

### `video/render.mjs`

- `const PORT = 1431;`: The screenshot tests use 1430, so both can run at once.

### `video/stage.html`

- `const BEAT = 60 / 128, T0 = 0.438;`: Music grid: 128 BPM, first beat at 0.438 s.
