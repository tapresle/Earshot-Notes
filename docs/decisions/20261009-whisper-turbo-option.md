# Whisper large-v3-turbo as an optional transcription model

- **Status:** Accepted
- **Date:** 2026-10-09

## Context

Earshot Notes comes with Whistle, which runs on the needle engine. Whistle is very small and fast. But it makes many errors in two cases:

- technical terms.
- call audio. Call apps make the sound only as good as a phone.

#25 looked for a model that makes fewer errors. The model had to:

- run on the device.
- fit the GPL 3.0 license of Earshot.
- run on Windows and Linux as well as macOS, because Earshot can support them later.

## Decision

Offer Whisper large-v3-turbo (`ggml-large-v3-turbo-q5_0.bin`, 574 MB) as a download that you can choose. It runs through whisper.cpp, which the build makes from source code at a pinned release. Whistle stays in the app and stays the default. So transcription works from the first launch.

## Evidence

From [`docs/benchmarks/20261009-transcription-models.md`](../benchmarks/20261009-transcription-models.md):

- Word errors on synthetic speech: 10.9% for clean audio, and 12.8% at phone quality. Whistle had 23.1% and 26.6%.
- At phone quality, turbo got 18 of 26 technical terms right. Whistle got 7.
- On a real call of two hours, Whistle mangled technical phrases and questions from the other side. Turbo transcribed them.
- On Metal on an M5 Max, it ran about 39 times faster than real time. It used less than 1 GB of memory.

## Alternatives considered

- **The main engine of Cactus (Whisper, Moonshine, and Parakeet, as Cactus publishes them):** Only these groups can use it under its license: people, small organizations, schools, and non-profits. So it cannot ship in Earshot, which is GPL-3.0-only. Only Whistle runs on needle.
- **FluidAudio (Parakeet on the Neural Engine of Apple):** It is fast and under Apache 2.0. But it runs only on Apple platforms. So Windows and Linux would need a second engine.
- **sherpa-onnx (Parakeet, Whisper, and more):** It runs on all three systems and is under Apache 2.0. But it ships ONNX Runtime, which is a large dependency. It was the backup if Whisper did not do well.
- **Whisper small:** It is 190 MB, and about 3.5 times faster on the CPU. But it makes clearly more errors (17.6% and 19.4%). The Mac does not offer it. Look at it again as the fallback for Windows and Linux computers whose CPUs are too slow for turbo.
- **The Q8_0 file of turbo (874 MB):** #112 measured it on the same synthetic speech. It made no fewer errors than Q5_0 (10.4% and 13.0% word errors, and 17 of 26 terms at phone quality). But it is a download 300 MB larger, and it uses about 0.3 GB more memory.
- **Whisper as the default:** It makes fewer errors. But you would have to download 574 MB before your first recording. So **Settings** offers it instead.

## Consequences

- whisper.cpp (MIT) becomes a native dependency. The build makes it from source code for each platform. It has a small C interface, and a binding like `needle-sys`. Its license joins the notices in the app. The Whisper weights (MIT) are not in the app. They download from Hugging Face, like the summary models.
- whisper.cpp and llama.cpp each include ggml. One binary cannot link two copies of ggml. So whisper.cpp is a separate dynamic library. It exports only the C interface of Earshot. The app bundle holds it, and the app opens it when you first use Whisper. The library adds about 6.6 MB to the app.
- The app downloads, pins, and checks the model the same way as the summary models. You choose it in **Settings**.
- Whisper has no keyword biasing. So the app does not send the terms of your vocabulary to it. A prompt that listed the terms made it a little worse. **Heard as** corrections and the spellings in summaries still apply.
- When you choose Whisper, it loads when the app starts, and it stays loaded, the same as Whistle. So no recording waits for it (it takes about 3 seconds to load). This keeps about 1 GB of memory in use while the app is open. **Settings** tells you this.
- On quiet clips, Whisper writes sound labels such as `[BLANK_AUDIO]`. Earshot removes them. Like Whistle, Whisper also invents "Thank you.". The phantom filter that the app already had catches it.
- The README, the website, and the app describe both models, with the main results from the benchmark.

## Update: the Cactus engine (#191)

Since #191, the app uses the Cactus engine 4.2.2. This is the new name of needle, not the main Cactus engine that this record rejects. Its license is Apache 2.0, with no limit on who can use it. On 2026-12-06, Cactus named only Whistle as its speech model. So this change does not give Earshot other transcription models. See [`20261003-needle-prebuilt-static-engine.md`](20261003-needle-prebuilt-static-engine.md).
