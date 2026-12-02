# Build, CI, and tooling: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `.github/dependabot.yml`

- `File overview`: Weekly dependency updates. Minor and patch updates arrive as one grouped pull request per ecosystem; each major update gets its own, so a breaking release can't hold back the safe ones. The needle engine, Whistle, and the summary models aren't packages; the upstream workflow (.github/workflows/upstream.yml) tracks those.
- `minijinja:`: minijinja-contrib builds on minijinja, so a major release of one fails to compile without the other. Dependabot uses the first group that matches, so this one has to come before the catch-all.
- `- dependency-name: llama-cpp-2`: Moving llama.cpp needs RUNTIME_VERSION and the models' min_runtime updated and the summary benchmark rerun (see the update policy in AGENTS.md). The upstream workflow reports new versions instead.
- `- package-ecosystem: github-actions`: Keeps each action pinned to a commit SHA and updates the version comment.

### `.github/workflows/ci.yml`

- `File overview`: Frontend checks and the license notices check. Both run on Linux: neither builds native code.
- `- run: npm ci`: The notices list license texts from node_modules.

### `.github/workflows/rust.yml`

- `File overview`: Rust format, lint, and tests. These need macOS 26 on Apple Silicon: the prebuilt Cactus engine supports nothing else, and the build targets macOS 26. It takes several minutes, so it runs only when Rust or its inputs change.
- `- name: Read the runner image version`: The cargo cache key includes the image version. Stop here if the runner doesn't set it, because an empty value would leave the key the same on every image.
- `- name: Cache native engines and models`: Keyed on the pins in the scripts and the whisper.cpp interface, so a change refetches or rebuilds. fetch-native.sh verifies every file's checksum either way.
- `key: cargo-macos-26-${{ steps.image.outputs.version }}-${{ github.event.repository.name...`: The build records absolute paths, so the key includes everything those paths depend on. The repository's name is in the checkout folder, so a cache from before a rename can't be reused. The runner image sets the Homebrew paths, such as OpenSSL's versioned folder that llama.cpp's CMake cache stores, so a cache from another image can't be reused either.
- `- run: cargo test --workspace`: The hosted runner's virtual GPU runs the tiny test model in minutes; the CPU takes seconds.

### `.github/workflows/screenshots.yml`

- `File overview`: Checks that docs/screenshots matches the UI. Runs on macOS because the UI uses the system font, which Linux would replace. It runs only when the UI, the preview, or the screenshots change.
- `runs-on: xcode-27`: macOS 27, the version the committed screenshots are rendered on. GitHub names this image after its Xcode version; there is no macos-27 label.
- `- name: Upload the rendered screenshots`: The rendered screenshots and their differences, so a contributor can see what changed and commit the new images if the change is intended.

### `.github/workflows/upstream.yml`

- `permissions:`: Reads the repository and writes only the tracking issue.
- `- run: node scripts/upstream/check.ts > "$RUNNER_TEMP/report.md"`: The check uses only Node's standard library, so it needs no npm ci.

### `netlify.toml`

- `File overview`: The website (#45): a static page in site/, served as is, with no build step.
- `ignore = '[ "$CACHED_COMMIT_REF" != "$COMMIT_REF" ] && git diff --quiet "$CACHED_COMMIT...`: Skip the deploy, including pull request previews, when neither site/ nor this file changed since the last build. Exit 0 skips; anything else builds. Without a cache, CACHED_COMMIT_REF equals COMMIT_REF, so it always builds then, and a failed comparison builds too.
- `Content-Security-Policy = "default-src 'none'; img-src 'self'; style-src 'self'; base-u...`: Everything the page uses comes from this site: no scripts, fonts, or requests elsewhere.

### `playwright.config.ts`

- `stylePath: "screenshots/screenshot.css",`: Native select arrows differ between macOS builds by about 34 pixels each, so the screenshots draw selects without them.

### `screenshots/screenshot.css`

- `File overview`: Applied only while Playwright takes the screenshots (stylePath in playwright.config.ts), never in the app. Chromium draws a native select's arrow differently on different macOS builds, by more than the check tolerates, so the screenshots show selects as plain boxes without it.

### `scripts/benchmark/run.test.ts`

- `const runs = [`: 3 GB fixed, plus 200,000 bytes a token: 3 GB + 32,768 * 200,000 is about 9.1 GB.

### `scripts/benchmark/run.ts`

- `File overview`:

  ```text
  Benchmarks summary models (#8): summarizes the synthetic meetings in
  src-tauri/tests/fixtures/meetings/ with each model through the app's own
  summary code (the summary_eval example), at three lengths, and measures each
  run's peak memory. Each run is its own process under `/usr/bin/time -l`.
  Its maximum resident set size counts the model's memory-mapped weights and
  Metal's buffers. The peak memory footprint leaves out the mapped weights, so
  it's recorded but not compared with the budget.

    npm run benchmark -- [--out results.jsonl] [model.gguf ...]
    npm run benchmark -- --report results.jsonl

  Without models, it runs every GGUF in src-tauri/tests/models/ except the
  test model. Results go to docs/benchmarks/YYYYMMDD-summary-models.jsonl by
  default. Each run is appended as one line, with
  the machine's details, so runs from several Macs can share a file. Prints a
  Markdown report at the end, or for an existing file with `--report`.
  ```
- `export const BUDGET_BYTES = 10 * 1024 ** 3;`: The most memory the summary model may use during a call on a 16 GB Mac.
- `peak_resident_bytes: number;`: The mapped weights, Metal's buffers, and everything else resident.
- `peak_footprint_bytes: number;`: The same without the mapped weights.
- `export function contextUsed(run: Run): number`: The context the run created, in tokens. One pass creates a context of the prompt plus the room for the notes. Condensing fills each part close to the model's context size, so that's used as the estimate.
- `export function fitMemory(runs: Run[]): MemoryFit | null`: Least-squares fit of peak memory against context used. Needs two or more distinct contexts.

### `scripts/build-macos.sh`

- `File overview`:

  ```text
  Builds the signed macOS app and disk image, and notarizes both when it can.

  Signing identity, in order of preference:
    1. APPLE_SIGNING_IDENTITY, if set.
    2. The first "Developer ID Application" certificate in your keychain.
    3. The first "Apple Development" certificate in your keychain.
    4. Ad-hoc signing ("-"), which runs on this Mac but makes macOS ask for
       microphone and audio permissions again after each rebuild.

  Notarization needs a Developer ID identity and one set of credentials:
    - An App Store Connect API key (recommended): APPLE_API_KEY (the key ID),
      APPLE_API_ISSUER (the issuer ID), and APPLE_API_KEY_PATH (the .p8 file).
    - An Apple ID: APPLE_ID, APPLE_PASSWORD (an app-specific password), and
      APPLE_TEAM_ID.
  Tauri notarizes and staples the app; this script then signs, notarizes, and
  staples the disk image, and checks both with Gatekeeper. Without credentials,
  the build is signed but not notarized, and the script says so.
  ```

### `scripts/build-whisper.sh`

- `File overview`: Builds whisper.cpp from source at a pinned commit, with the C interface in src-tauri/crates/whisper-sys/native, into one dynamic library: src-tauri/vendor/whisper/macos-arm64/libearshot_whisper.dylib. The library carries its own copy of ggml and exports only the earshot_whisper_* functions. llama.cpp's copy of ggml is linked into the app itself, and two copies in one image would clash; in a separate library with hidden symbols, they can't. fetch-native.sh runs this. It skips the build when the library is already built from the same commit and interface.
- `cmake -S "$SRC" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release \`: GGML_NATIVE=OFF targets every Apple Silicon Mac, not only this one.

### `scripts/notices/about.toml`

- `File overview`: cargo-about configuration for scripts/generate-notices.sh. Only crates compiled into the shipped app count: normal dependencies for the macOS Apple Silicon target. Build and dev dependencies don't ship.
- `accepted = [`: Licenses a dependency may use. A new dependency under any other license makes the script fail, so the license gets a look before it ships.

### `scripts/notices/js-notices.mjs`

- `File overview`: Prints the license notices for the JavaScript packages that ship in the app. Shipped packages are the production dependency tree in package-lock.json (every package not marked `dev`). Dev dependencies such as Vite, ESLint and the test tools only run at build time and aren't bundled. Each package's license files are read from node_modules, so run `npm install` first. A package published without a license file can have one in scripts/notices/npm-fallback/<package name>/. The script fails if a shipped package has neither, or if node_modules doesn't match the lockfile. Usage: node scripts/notices/js-notices.mjs > notices.txt

### `scripts/upstream/check.test.ts`

- `const NEEDLE_CHANGED = [`: Responses recorded from the Hugging Face and crates.io APIs on 2026-10-06, trimmed to the fields the check reads.
- `const CACTUS_RELEASES = [`: Recorded from the Cactus repository on 2026-11-30, trimmed to the fields the check reads, plus a newer folder without a macOS build and a folder that isn't a version.

### `scripts/upstream/check.ts`

- `File overview`:

  ```text
  Reports newer versions of what Earshot pins: the needle engine and Whistle
  (scripts/fetch-native.sh), the summary models (src-tauri/src/models/mod.rs),
  whisper.cpp (scripts/build-whisper.sh), and llama-cpp-2 (src-tauri/Cargo.lock).
  Prints a Markdown report, or nothing when everything is current. Run weekly
  by .github/workflows/upstream.yml:

    node scripts/upstream/check.ts

  Pins are read from the files that define them, so this script never needs
  editing when a pin moves. A Hugging Face pin counts as outdated only when
  its pinned file changed on `main`; commits that touch only a README don't.
  The needle engine is the exception: upstream publishes it in one folder per
  version, so the check compares the pin with the newest version's file.
  Upstream versions already reviewed and declined are listed in
  scripts/upstream/reviewed.json and aren't reported again.
  ```
- `const NATIVE_RELEASES: Record<string, ReleaseFolders> =`: Native pins whose newer versions are published as release folders. On 2026-11-05 Cactus Compute removed the engine from needle3 and now publishes it as the Cactus engine, one folder per version, deleting superseded folders. Looking there works whichever repository the pin names.
- `const commit = info.lastCommit;`: Link the folder at its commit: upstream deletes superseded folders from `main`.
- `export async function checkRelease(`: Reports a repository whose latest release is newer than the pinned tag. GitHub never picks a prerelease as latest.
- `export async function checkAll(`: Checks every pin, one request at a time; there are only a handful.
- `headers: { "User-Agent": "Earshot upstream check (github.com/tapresle/Earshot-Notes)", ...`: crates.io and GitHub refuse requests without a user agent.

### `site/styles.css`

- `File overview`: Earshot Notes website. System fonts only: the site loads nothing from other domains.
- `--accent: #5b21b6;`: The icon's violet, darkened for text and controls to meet WCAG AA.

### `src-tauri/Cargo.toml`

- `[profile.dev.package."*"]`: Debug info for third-party crates makes up most of target/debug and is rarely needed. Workspace crates keep full debug info for backtraces and the debugger.

### `src-tauri/icons/source/draw-icon.swift`

- `File overview`:

  ```text
  Draws the Earshot Notes app icon: white sound wave arcs on a violet gradient, in
  the macOS icon grid's rounded square (824 points with 100-point margins on
  a 1024 x 1024 canvas). Regenerate every icon size with:

    swift src-tauri/icons/source/draw-icon.swift src-tauri/icons/source/icon.png
    npx tauri icon src-tauri/icons/source/icon.png

  then delete the android and ios folders and 64x64.png that `tauri icon`
  also writes, because the app doesn't target them.

  The arcs come from the Icon Composer document's SVG layer. The outline comes
  from the transparency of Earshot-1024.png, Icon Composer's export of that
  document, so the corners match Apple's shape exactly; macOS 26 puts icons
  whose shape doesn't match on a gray background.
  ```
- `let arcs = glyph()`: The arcs span x 152 to 872 and y 156 to 868 (from the top) in the export.

### `src-tauri/icons/source/draw-tray-icons.swift`

- `File overview`:

  ```text
  Draws the menu bar icons: the app icon's sound wave arcs as black template
  images, which macOS tints for the menu bar's appearance. The recording
  variant adds a filled dot. Regenerate with:

    swift src-tauri/icons/source/draw-tray-icons.swift src-tauri/icons/tray

  Each image is 36 x 36 pixels, the 2x size of an 18-point menu bar icon.
  ```
- `let minimumStroke = 2.0`: The thinnest stroke the arcs get, in the SVG's units. The app icon's outer arcs are thinner (1 to 1.5), which fades away at menu bar size; the inner arcs are left alone, because thickening them closes the gaps between them.
- `ctx.saveGState()`: The SVG is white; draw it as a mask so the template is black.
