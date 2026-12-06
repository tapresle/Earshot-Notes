# Highlight video: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These notes were once comments in the code. The code has no comments now (see [Ban code comments](20261202-no-code-comments.md)). Each note tells you why a part of the code works the way it does. The heading above a note names the file. The `Code:` line under a note is the line that the comment sat above, as it read on 2026-12-02. When you change that code, change or remove its note here.

## Decisions

### `video/audio.mjs`

- The music and the sound effects come from Freesound. The script downloads them the first time you need them, and checks each one against a pinned SHA-256 checksum. They are not committed.
  Code: the whole file

### `video/make.mjs`

- This is the loudness of the soundtrack. It was set one time, by ear. One fixed gain gets to it. So if you make the video again, longer or with more sound, the level stays the same.
  Code: `const TARGET_LUFS = -21.8;`

### `video/mix.mjs`

- The music plays at 100 BPM. Slowed to 96 BPM, three of its beats fill one beat of the 128 BPM grid of the video. So 3 bars of music fill 4 bars of video, and every cut between scenes falls on a downbeat. To make the video 4 bars longer, add 3 bars of music.
  Code: `const STRETCH = 0.96;`
- These filters keep the main sound of the click, and remove its one-sample spike. That spike made the mix too loud at its peak.
  Code: `if (cue.name === "click") chain += ",highpass=f=250,lowpass=f=5000";`
- The mix uses one fixed gain, never `loudnorm` or a limiter. Both of those made the loud parts sound rough.
  Code: `filters.push('[mix]atrim=0:${DURATION},volume=${gainDb.toFixed(2)}dB[out]');`

### `video/render.mjs`

- The screenshot tests use port 1430. The video uses 1431, so both can run at the same time.
  Code: `const PORT = 1431;`

### `video/stage.html`

- This is the grid of the music: 128 BPM, with the first beat at 0.438 seconds.
  Code: `const BEAT = 60 / 128, T0 = 0.438;`
