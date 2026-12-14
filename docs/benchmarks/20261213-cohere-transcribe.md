# Transcription models: Cohere Transcribe 2

Measured December 13, 2026, for [#282](https://github.com/tapresle/Earshot-Notes/issues/282), on an Apple M5 Max with 128 GB of memory and macOS 27.2.1.

**Result:** On noisy call audio, Cohere Transcribe 2 Nano makes about 40% fewer word errors than Whisper large-v3-turbo. It is also a smaller download, uses less memory, and is about 16 to 18 times faster on the CPU only. On clean audio, Turbo, Nano, and the 2B model are equal. Earshot can't use Nano yet. The `llama-cpp-2` crate that Earshot pins doesn't have the support for it. See [Decision](#decision): Nano comes as a beta engine, and Whisper stays for now.

## What was compared

| Engine | Model | Files | How it ran |
|---|---|---|---|
| needle 3.1 | Whistle (bundled today) | 17 MB | Metal, through the app's `Whistle` code |
| whisper.cpp `v1.9.5` | Whisper large-v3-turbo, Q5_0 | 574 MB | `whisper-cli`, Metal or CPU only |
| llama.cpp `7bc9394` | Cohere Transcribe 2 Nano (450M), Q8_0 | 90 MB model and 383 MB `mmproj`, 473 MB in all | `llama-server`, Metal or CPU only |
| llama.cpp `7bc9394` | Cohere Transcribe 2 (2B), Q8_0 | 161 MB model and 2,105 MB `mmproj`, 2.27 GB in all | `llama-server`, Metal or CPU only |

- The Cohere files come from `ggml-org/cohere-transcribe-2.0-nano-GGUF` at revision `5f9f904` and `ggml-org/cohere-transcribe-2.0-GGUF` at revision `85835b3`. Each file matched its SHA-256 on Hugging Face.
- llama.cpp `7bc9394` is the merge of [ggml-org/llama.cpp#34034](https://github.com/ggml-org/llama.cpp/pull/34034), which adds the model. The server got each clip on `/v1/audio/transcriptions`, with `language=en` and `temperature=0`.
- The `mmproj` file holds the encoder, which does most of the work. The model file holds a small decoder.
- CPU-only runs used 8 threads. They stand in for Windows and Linux computers without a usable GPU. For llama.cpp, a CPU-only run used `-ngl 0 --no-mmproj-offload`.

## Can Earshot run it today?

No. The support is in llama.cpp, but not yet in a Rust crate that Earshot can use.

- The pinned `llama-cpp-2 0.1.161` (released November 3, 2026) doesn't have the model. Its `tools/mtmd/clip-impl.h` has no `COHERE_ASR_V2` projector.
- llama.cpp added the model on December 11, 2026. On December 13, the newest crate was still 0.1.161. The `llama.cpp` submodule on `utilityai/llama-cpp-rs` `main` was older than the merge.
- The C functions that the model needs are already in the pinned `llama.h`: `llama_process`, `llama_model_has_encoder`, and `llama_model_decoder_start_token`. The Rust crate also has the audio functions already: `MtmdBitmap::from_audio_data`, `MtmdContext::tokenize`, and `eval_chunks`. Earshot doesn't turn on the crate's `mtmd` feature today.
- `llama-cpp-rs` `main` removed the `get_` prefix from its methods on December 11, 2026. The next crate release will probably break some calls in `src-tauri/src/llm/`.
- The decoder sees one audio clip at a time. Text from one clip doesn't carry to the next clip.

## Synthetic speech with known text

The test used the 30 sentences in the appendix of [`20261009-transcription-models.md`](20261009-transcription-models.md). 20 of them are technical. The macOS voices Samantha, Daniel, Karen, and Moira spoke them in turn, with `say`. The clips have 117 seconds of speech in all. Each clip was transcribed whole, in three versions:

- **Clean:** the audio from `say`, at 16 kHz.
- **Phone band:** the clean audio filtered to 300 Hz to 3.4 kHz, eighth-order.
- **Hard:** the speech at half volume, mixed with pink noise at about 10 dB below the speech, then the phone band filter, then converted to 8 kHz μ-law and back to 16 kHz. A phone line uses μ-law. This is closer to the other side of a bad call.

The table gives word errors (substitutions, insertions, and deletions) out of 376 words, and the technical terms that are right out of 34. Before the count, the scorer changes the text to lowercase, removes punctuation, and writes numbers as words. Thus "10%" and "ten percent" match. A technical term is right when its words show in the transcript, with any case. "Rollback" and "roll back" both count.

| Engine | Clean | Phone band | Hard |
|---|---|---|---|
| Whistle | 41 errors, 19 terms | 44 errors, 18 terms | 93 errors, 7 terms |
| Whisper large-v3-turbo | 12 errors, 30 terms | 13 errors, 29 terms | 27 errors, 28 terms |
| **Cohere Transcribe 2 Nano** | 11 errors, 29 terms | 11 errors, 29 terms | **16 errors, 29 terms** |
| **Cohere Transcribe 2 (2B)** | 10 errors, 30 terms | 10 errors, 30 terms | **14 errors, 30 terms** |

- **Clean and phone band don't separate the strong engines.** Turbo, Nano, and 2B make almost the same errors. The voices cause most of them: all three wrote "retrieves" for "retries", "middle way" for "middleware", and "rejects" for "regex". A difference of one or two errors is noise.
- **The hard version separates them.** Nano makes 16 errors, and Turbo makes 27. On this audio, Turbo also lost "TypeScript" and "enum".
- **CPU only gives the same text.** For Turbo, Nano, and 2B, the CPU-only transcripts on clean and phone band audio match the Metal ones, with the same scores.
- **The Cohere models are stable.** Three Metal runs of each Cohere model on clean and phone band audio gave the same text each time.
- **Terms that every strong engine missed:** "dead letter queue" (all wrote "dead letter Q") and "regex". On clean and phone band audio, Nano and 2B also wrote "feature flagged" for "feature flag".

### Why these numbers don't match October

On October 9, 2026, Turbo made 41 errors on clean audio. Now it makes 12. The models didn't change. The audio did:

- The voices on macOS 27.2 sound different. In October, one voice garbled some sentences for every engine. That doesn't happen now. The clean clips are 117 seconds long, not 125.
- The 26 technical terms from October aren't recorded anywhere. This run counts all 34 technical terms in sentences 1 to 20, which are listed in [Reproducing](#reproducing).

Compare a new engine with the numbers here, not with the October numbers.

## The vocabulary fixture

`src-tauri/tests/fixtures/speech-vocabulary.wav` has two invented names, "Bluefin Ledger" and "Corvina". Each engine transcribed it with no keywords.

| Engine | Text |
|---|---|
| Whistle | "Bluef in leisure", "Corvina" |
| Whisper large-v3-turbo | "Bluefin ledger", "Corvina" |
| Nano and 2B | "Bluefin Ledger", "Corvina" |

The Cohere models can't take vocabulary terms. The model card says that they take no text prompt and no custom vocabulary. The llama.cpp server also sends no extra context to this model. Earshot's **Heard as** corrections and summary spellings would still apply, as they do for Whisper today.

## Clips with no speech

Eight clips of 5 seconds each had no speech: digital silence, faint white noise at two levels, pink noise, brown noise, a 60 Hz hum, pink noise in the phone band, and a regular click. The table counts the clips where an engine wrote any text, before the app's phantom filter.

| Engine | Clips with text | What it wrote |
|---|---|---|
| Whistle | 2 of 8 | "Thank you." on brown noise and on the clicks |
| Whisper large-v3-turbo | 8 of 8 | "." on 6, "you" on silence, "Thank you." on the clicks |
| Nano | 1 of 8 | "And then we have the, the, the, ..." on digital silence |
| 2B | 0 of 8 | nothing |

The Nano result on digital silence is a loop, not a short phrase. The phantom filter (`transcribe/phantom.rs`) drops only listed phrases, such as "thank you", and repeats of them, so it would not catch this loop. The app's chunker (`src-tauri/src/chunker.rs`) marks audio as speech only above a minimum level, so it should not send a clip of only silence. An engine for Nano still needs a guard and a test for this case.

## Speed and memory

| Engine | Metal: 30 clips, 117 s of speech | CPU only, 8 threads | Peak memory, Metal | Peak memory, CPU |
|---|---|---|---|---|
| Whistle | 0.6 s | not run | 0.06 GB | not run |
| Whisper large-v3-turbo | 5.0 s clean, 5.1 s phone | 58 s clean, 56 s phone | 0.98 GB | 0.95 GB |
| **Nano** | **3.7 s clean, 2.5 s phone** | **3.3 s clean, 3.5 s phone** | **0.67 GB** | **0.74 GB** |
| 2B | 6.4 s clean, 6.2 s phone | 9.7 s clean, 10.5 s phone | 2.45 GB | 2.57 GB |

- Metal times are the median of three runs. CPU-only times are one run. All times include loading the model once.
- Whisper and Whistle times are the run time of the process. Cohere times are the server's load time plus the time of each request on the local server. The request times include a small cost for HTTP.
- Memory is the process's peak memory footprint, as in the October comparison.
- On Metal, Nano runs at about 30 to 45 times real time, and each clip takes about 0.1 seconds. That is fast enough for the live preview and for recording.
- On the CPU only, Nano is about as fast as on Metal, and about 16 to 18 times faster than Turbo. That matters for Windows and Linux ([#135](https://github.com/tapresle/Earshot-Notes/issues/135) and [#136](https://github.com/tapresle/Earshot-Notes/issues/136)).
- The 10 GB budget on a 16 GB Mac includes a summary model loaded at the same time. The heaviest one, Ministral 3 8B, peaks at 7.2 GB in [`20261212-models.md`](20261212-models.md). With it, Nano comes to about 7.9 GB and the 2B model to about 9.7 GB. That benchmark counts peak memory in a different way (maximum resident set size), so these sums are approximate. The 2B model leaves almost no margin.
- For the 2B model, Metal can't use flash attention, and llama.cpp warns that this uses more memory. The 2.45 GB peak includes that cost.

## What this run doesn't answer

- **A real call.** The October comparison also used a two-hour call kept with **Keep audio recordings**. This run didn't use a real recording. The hard version stands in for it, but a real call is still the best check.
- **Speed on a base chip.** All runs used an M5 Max.
- **Word timestamps.** The GGUF files leave out the parts of the model that time the words. The original model times words at 10 ms. This run didn't measure whether that would help the phantom filter or diarization ([#27](https://github.com/tapresle/Earshot-Notes/issues/27)).
- **Other languages.** Earshot transcribes English only, so this run tested English only.

## Decision

Agreed on December 14, 2026, in #282:

- **Nano comes as a third engine, marked Beta.** Whistle stays the bundled default. Whisper large-v3-turbo stays as it is.
- **Whisper stays for now.** The final choice between Whisper and Nano comes before version 1.0, and before any work on Windows or Linux ([#135](https://github.com/tapresle/Earshot-Notes/issues/135) and [#136](https://github.com/tapresle/Earshot-Notes/issues/136)). Each platform would need its own build of whisper.cpp, so the choice changes how much work those ports are.
- **The beta period gives the data for that choice.** It must include Nano on real calls, which this run didn't test.

Still open, for the work on the engine:

- **The work waits for a `llama-cpp-2` release that includes llama.cpp `7bc9394`.** The update follows the llama.cpp update policy in `AGENTS.md`: the summary tests and `npm run benchmark` must show no regression.
- **The engine needs a guard for the loop on digital silence**, with a test.
- **The 2B model doesn't earn its place.** It is a little more accurate than Nano, but it is a 2.27 GB download and uses 2.45 GB of memory.

## Reproducing

1. Build `llama-server` from llama.cpp `7bc9394` with CMake. Metal is the default on macOS. Build `whisper-cli` from whisper.cpp `v1.9.5`.
2. Download the four Cohere Q8_0 files at the revisions above, and check each file's SHA-256.
3. Make the clean clips with `say -o <file> --data-format=LEI16@16000 --channels=1`, and turn the voices Samantha, Daniel, Karen, and Moira in that order.
4. Make the phone band clips with `ffmpeg -af "highpass=f=300:p=2,highpass=f=300:p=2,lowpass=f=3400:p=2,lowpass=f=3400:p=2"`.
5. Make each hard clip from its clean clip. Mix `volume=0.5` speech with `anoisesrc=c=pink:a=0.13` noise (seeded with the sentence number, `amix` with `normalize=0`), apply the phone band filter, and use `aresample=8000` with `pcm_mulaw`. Then convert the result back to 16 kHz `pcm_s16le`.
6. Start `llama-server -m <model> --mmproj <mmproj> -ngl 99 -t 8 --temp 0 -np 1`. Send each clip to `/v1/audio/transcriptions` with `language=en` and `temperature=0`.
7. Run `whisper-cli -l en -nt -np -otxt -t 8` on the same clips. For CPU only, add `-ng`.
8. Score each transcript against its sentence with the rules in [Synthetic speech with known text](#synthetic-speech-with-known-text).

The 34 technical terms, by sentence: 1 PATCH, endpoint, null. 2 nullable, migration. 3 query params, API, payload. 4 webhook, dead letter queue. 5 refactor, async, awaits. 6 staging, Kubernetes. 7 GitHub, pull request. 8 JSON, schema, integer. 9 OAuth. 10 feature flag. 11 cron. 12 regex. 13 test coverage. 14 middleware. 15 rollback. 16 cache, latency. 17 TypeScript, enum. 18 linter. 19 SQL. 20 runbook.

Every transcript from this run is in `20261213-cohere-transcribe.jsonl`. Each line has the engine, the device, the audio version, the clip, and the text.
