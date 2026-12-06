# Capture microphone and system audio as separate streams

- **Status:** Accepted
- **Date:** 2026-10-03

## Context

Meeting note apps that you pay for transcribe both sides of a call. They do this without a bot that joins the meeting. Earshot Notes must do the same. Two limits of Whistle make this harder:

- Whistle cannot tell speakers apart (it has no speaker diarization).
- Whistle takes at most 30 seconds of 16 kHz mono audio at a time.

## Decision

Record two separate streams of audio:

- The microphone. Its lines get the label "Me".
- The system audio, which is what your Mac plays. Its lines get the label "Them".

The app changes each stream to 16 kHz mono. Then it cuts each stream at pauses, into parts of 28 seconds or less.

How each system records the system audio:

- **macOS:** Core Audio process taps. macOS has this API from version 14.2. The app needs macOS 26, because of the needle engine. The app reaches the taps through a small Objective-C static library with a C ABI, in `src-tauri/crates/macos-audio`. The first plan used Swift. Objective-C replaced it for two reasons:
  - Every API that the library uses is in C or Objective-C.
  - To link a Swift static library into Rust, you must connect the Swift runtime by hand.
- **Windows (later):** WASAPI loopback, through `cpal`.
- **Linux (later):** a monitor source of PulseAudio or PipeWire.

## Alternatives considered

- **The microphone only:** This is simpler. But when you wear headphones, it does not hear the other side. Also, it cannot tell speakers apart.
- **A model that tells speakers apart (diarization):** This adds a second model, and the time that it takes. Also, it still gives only labels such as "Speaker 2", not names.

## Consequences

- You get labels for the speakers with no model. But everyone on the other side of the call shares one label, "Them".
- The app needs macOS 26 in all cases (see the needle ADR). macOS 26 has process taps.
- The app needs two permissions: the microphone, and audio capture.
  - Before a recording starts, the app finds out if you denied the microphone.
  - macOS has no public API for the permission to record system audio. So the app checks it and asks for it through the private TCC framework (`TCCAccessPreflight` and `TCCAccessRequest` for `kTCCServiceAudioCapture`). `crates/macos-audio` loads these functions while the app runs. So before a recording starts, the app also finds out if you denied this permission. Then it records with the microphone only, and shows a warning.
  - A later macOS can remove those functions. Then the app starts the tap anyway, and macOS asks you for the permission. The transcript panel tells you where to allow it.
- Each stream starts on its own. If one stream fails, the recording continues with the other. The window names the source that is missing.
