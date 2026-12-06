# Link the prebuilt needle engine statically

- **Status:** Accepted
- **Date:** 2026-10-03

## Context

The plan was to build needle from its source code, and to make the Rust bindings with `bindgen`. But the GitHub repository of needle holds only the Python package. The engine itself comes as ready-made files (prebuilt binaries) on Hugging Face (`Cactus-Compute/needle3`, Apache-2.0). For each platform, including `windows-x86_64` and `linux-x86_64`, there is:

- a static library.
- a shared library.
- the header, `needle.h`.

## Decision

- Link `macos-arm64/libneedle.a` into the app (statically), through a `needle-sys` crate. The crate declares the functions by hand with `extern "C"`. The header has only about 10 functions, so `bindgen` does not earn its cost to the build.
- `scripts/fetch-native.sh` downloads the library and `whistle.cact`. It gets each at a pinned Hugging Face revision, and checks its SHA-256 checksum. The repository holds neither file. It holds only the header and the license, under `src-tauri/vendor/needle/`.

## Findings from the spike

- The library runs only on arm64. It needs only libc and libc++. It has no network symbols and no URLs.
- Results with engine 3.1.0 and Whistle 2.0.0 on an M-series Mac:
  - The model loaded in 4 ms.
  - A clip of 4.3 s took about 21 ms.
  - A clip of 30 s took about 99 ms.
- A clip longer than 30 s gives an error. Silence gives an empty text and an empty language.
- When the output buffer is too small, `needle_transcribe` cuts the text short, says nothing, and still reports success. The wrapper finds a full buffer, and tries again with a larger one.

## Consequences

- You cannot change or audit the source code of the engine. But the static link and the pinned checksums make sure that each build has the same binary.
- The macos-arm64 `libneedle.a` (engine 3.1.0) was compiled for macOS 26. So the app needs macOS 26 or later. Before 2026-10-03, the minimum was 14.4. To lower it, you need a build of the engine for an older macOS.
- To move to a new version, change the pins in `scripts/fetch-native.sh`. The planned update feature uses this.

## Update: the Cactus engine (#191)

On 2026-11-05 the company removed the needle files from `Cactus-Compute/needle3`. Now it publishes the engine as the Cactus engine, in `Cactus-Compute/cactus`, with one folder for each version. So #191 moved the app to Cactus engine 4.2.2. The decision above stays the same: a prebuilt static library, linked through `needle-sys`, with a pinned checksum. Some details changed:

- The library is now `releases/4.2.2/macos-arm64/libcactus.a`. The header (`cactus.h`) and the license are in `src-tauri/vendor/cactus/`.
- The functions that the app calls have the same signatures, but their names start with `cactus_`.
- When the output buffer is too small, engine 4 now fails, and gives the size that it needs. It does not cut the text short. So the Whistle wrapper tries again one time, at that size.
- Engine 4.2.2 is compiled for macOS 27.2. But it calls only functions of the C and C++ standard libraries that macOS 26 has. So the app still needs only macOS 26.
- `scripts/fetch-native.sh` keeps the `NEEDLE_` names of its variables, because the weekly check of upstream versions finds the pin of the engine by those names.
