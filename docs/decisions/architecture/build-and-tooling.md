# Build, CI, and tooling

## Notes

### `.github/dependabot.yml`

- Dependabot updates dependencies each week. For each ecosystem, minor and patch updates come together in one pull request. Each major update gets its own pull request. So a release that breaks things cannot hold back the safe updates. The Cactus engine, Whistle, and the summary models are not packages. The upstream workflow (`.github/workflows/upstream.yml`) tracks those.
  Code: the whole file
- Dependabot updates `minijinja` and `minijinja-contrib` together. `minijinja-contrib` is built on `minijinja`. So a major release of one does not compile unless the other changes too. Dependabot uses the first group that matches. So this group must come before the group that catches all other packages.
  Code: `minijinja:`
- A new llama.cpp needs more than a version change. `RUNTIME_VERSION` and the `min_runtime` of each model need an update, and the summary benchmark must run again (see the update policy in `AGENTS.md`). So Dependabot ignores it, and the upstream workflow reports new versions instead.
  Code: `- dependency-name: llama-cpp-2`
- The Tauri CLI stops a build when `@tauri-apps/api` and the Rust `tauri` crate have a different minor version. Dependabot can update `@tauri-apps/api` alone, but a new minor version of `tauri` also needs new versions of `tauri-build` and the plugins. On 2026-12-06, `@tauri-apps/api` 2.13.0 stopped the 0.4.0 build, because the crate was still at 2.12. So `package.json` keeps `@tauri-apps/api` in the minor version of the crate with a tilde range, and Dependabot ignores its minor and major updates. When you update `tauri` to a new minor version, change the range to match.
  Code: `- dependency-name: "@tauri-apps/api"`
- Each action stays pinned to a commit SHA. Dependabot updates the SHA and the version comment after it.
  Code: `- package-ecosystem: github-actions`

### `.github/workflows/ci.yml`

- This workflow runs the frontend checks, the check of the license notices, cargo deny, and the comment check. None of them builds native code, so all of them run on Linux.
  Code: the whole file
- Each workflow first finds the checks that the changed files need. A pull request waits only for those checks. The others show as skipped, and GitHub counts a skipped job as passing, even when it is a required check.
  Code: `changes:`
- A job skipped because a job in its `needs:` failed can also show as passing. So the job that compares the files must be a required check. Then its own failure blocks the merge. Each workflow gives that job a different name, because branch protection finds a required check by its name.
  Code: `name: CI changed files`
- The step writes the outputs with `>>` and no pipe. Without an explicit `shell:`, GitHub runs `bash -e` without `pipefail`. A pipe into `tee` would hide a failure of the script, and every check would skip and pass.
  Code: `run: node scripts/ci/changes.ts frontend notices deny >> "$GITHUB_OUTPUT"`
- Each run on a pull request shares a group with the other runs of that pull request, so a newer run cancels the older one. A push or a scheduled run has a group of its own. A push compares only with the commit before it, so a cancelled push run would leave its changed files unchecked.
  Code: `group: ${{ github.workflow }}-${{ github.event_name == 'pull_request' && github.ref || github.run_id }}`
- The comment check covers files in every area, including Rust files. So it runs on every pull request, in its own job, and does not wait for the frontend files to change.
  Code: `comments:`
- A new advisory can make cargo deny fail with no change to the dependencies. So the workflow also runs every Monday, and a scheduled run runs every check.
  Code: `- cron: "0 13 * * 1"`
- The license notices list license texts from `node_modules`, so the packages must be installed.
  Code: `- run: npm ci`

### `.github/workflows/macos-checks.yml`

- This workflow sets the `macOS checks` status on pull requests that the owner did not open. It starts each time a Rust or Screenshots run completes. The run that finishes last finds both results, and sets the status.
  Code: `workflow_run:`
- A run from a fork pull request can start this workflow. That is safe for the same reasons as in `retry-provisioning.yml`. GitHub uses the workflow file from `main`, and the job checks out `main` only. It uses the pull request only as a commit SHA.
  Code: `ref: ${{ github.event.repository.default_branch }}`
- The workflow finds the other two by their names. If one gets a new name, this workflow never starts for it. `scripts/ci/workflows.test.ts` checks the names.
  Code: `workflows: [Rust, Screenshots]`
- The Monday runs, the manual runs, and the runs on `main` have no pull request, so they need no status.
  Code: `if: github.event.workflow_run.event == 'pull_request'`
- The job must not have the name `macOS checks`. A job is also a check, and its result would look like the status.
  Code: `name: Report the macOS checks of other authors`

### `.github/workflows/retry-provisioning.yml`

- Sometimes GitHub has no macOS runner for a job. The job waits, runs no steps, and fails. A retry step inside Rust or Screenshots can never run, because the job runs no steps. So a separate workflow starts when one of those runs completes.
  Code: `workflow_run:`
- A run from a fork pull request can start this workflow. That is safe, because GitHub always uses the workflow file from `main`. The job checks out `main` only, to get the script. It uses the pull request only as a run ID, and it never runs code from the pull request.
  Code: `ref: ${{ github.event.repository.default_branch }}`
- The job re-runs a run one time only. A second attempt can also wait for a runner that never comes. One retry stops a long outage from causing a loop. A run that a newer push cancels ends as `cancelled`, not `failure`, so the filter skips it. The filter does not look at the event, so a Monday run or a manual run also gets its one retry.
  Code: `if: github.event.workflow_run.conclusion == 'failure' && github.event.workflow_run.run_attempt == 1`
- The job can re-run workflows and read check annotations. It needs nothing more.
  Code: `permissions:`

### `.github/workflows/rust.yml`

- This workflow checks the format of the Rust code, runs the linter, and runs the tests. It runs on macOS 26 on Apple Silicon. Earshot pins only the Apple Silicon build of the Cactus engine, and the build targets macOS 26. It takes several minutes. So it runs only when the Rust code or its inputs change, as `scripts/ci/changes.ts` decides. The job that compares the files runs on Linux. So a pull request with no Rust changes never waits for a macOS runner.
  Code: `if: needs.changes.outputs.rust == 'true'`
- The job skips the owner's pull requests, because `npm run ci:mac` checks them on the owner's Mac. The condition reads who opened the pull request, not who pushed last. So it still runs when the owner pushes to a Dependabot pull request. `scripts/ci/workflows.test.ts` checks this condition here and in `screenshots.yml`.
  Code: `github.event.pull_request.user.login != github.repository_owner`
- A push to `main` runs this job only when it changes a file that a shared cache or the job itself depends on. So the workflow also runs every Monday, on all files. That run finds two pull requests that each passed but break `main` together. It also saves the cargo cache on `main` again when the runner image changed or GitHub deleted the cache. Until then, the Rust jobs of pull requests are slower. To save the cache sooner, use **Run workflow** on `main`.
  Code: `- cron: "0 13 * * 1"`
- The key of the cargo cache includes the version of the runner image. If the runner does not set that version, the job stops here. An empty value would give the same key on every image.
  Code: `- name: Read the runner image version`
- The key of this cache comes from the pins in the scripts, from `src-tauri/.cargo/config.toml`, and from the whisper.cpp interface. So when one of them changes, the job downloads or builds the files again. Either way, `fetch-native.sh` checks the checksum of every file.
  Code: `- name: Cache native engines and models`
- The build writes full paths into its files. So the key includes everything that those paths depend on. The checkout folder has the name of the repository in it. So a cache from before a rename is not used. The runner image sets the Homebrew paths. One example is the folder of OpenSSL, which has a version in its name. The CMake cache of llama.cpp stores that path. So a cache from a different image is not used either.
  Code: `key: cargo-macos-26-${{ steps.image.outputs.version }}-${{ github.event.repository.name...`
- The virtual GPU of the hosted runner needs minutes to run the tiny test model. The CPU needs seconds. So the tests use the CPU.
  Code: `EARSHOT_TEST_CPU: "1"`
- Four tests run a real model, and they take about 3 minutes of the job (#406). So each of them has its own step and its own condition, and runs only when a file that it depends on changes. One step runs all the other tests, and one step runs the doc tests. Another step runs the tests of the two eval examples, which `cargo test --workspace` builds but does not run (#426). Together, the steps run every test. Every step has `--workspace`, so Cargo builds the dependencies with the same features each time and can use them again. The compiler still checks the types of a skipped test, because clippy runs on all targets.
  Code: `- run: cargo test --workspace --lib --bins --test gguf_context --test mcp`
- The condition compares with `'false'`, not with `'true'`. If someone forgets an output in the `changes` job, its value is empty, and the test runs.
  Code: `if: needs.changes.outputs.summarize != 'false'`
- A skipped step writes nothing to the log. So this step writes one line for each model test that the job skips.
  Code: `- name: Name the model tests that this run skips`

### `.github/workflows/screenshots.yml`

- This workflow checks that `docs/screenshots` matches the UI. The UI uses the system font of macOS, and Linux would use a different font. So it runs on macOS. It runs only when the UI, the preview, or the screenshots change, as `scripts/ci/changes.ts` decides. The job that compares the files runs on Linux, so a pull request with no UI changes never waits for a macOS runner. Like the Rust job, it skips the owner's pull requests.
  Code: `if: needs.changes.outputs.screenshots == 'true'`
- A push to `main` runs this job only when it changes `package-lock.json` or this workflow. So the workflow also runs every Monday, on all files.
  Code: `- cron: "0 13 * * 1"`
- This is macOS 27, the version that makes the committed screenshots. GitHub names this image after its Xcode version. There is no `macos-27` label.
  Code: `runs-on: xcode-27`
- The job uploads the new screenshots and their differences. A contributor can then see what changed. If the change is correct, they commit the new images.
  Code: `- name: Upload the rendered screenshots`

### `.github/workflows/upstream.yml`

- The workflow can read the repository. It can write only issues: the one that tracks updates and the one that lists new model candidates.
  Code: `permissions:`
- The check uses only the standard library of Node. So it does not need `npm ci`.
  Code: `- run: node scripts/upstream/check.ts > "$RUNNER_TEMP/report.md"`
- The model check runs in its own job. So a failure in the pin check does not stop it, and the reverse.
  Code: `models:`

### `.gitignore`

- Git ignores your own Claude Code settings. The other files in `.claude/` are shared, so Git keeps them.
  Code: `.claude/settings.local.json`
- This is a tool that measures private recordings on one Mac. Never commit it.
  Code: `src-tauri/examples/local_audio_probe.rs`
- `video/make.mjs` puts the finished video in the first folder, and the audio that it downloads in the second. `video/README.md` tells more.
  Code: `/video/out/` and `/video/.cache/`

### `.oxlintrc.json`

- Oxlint replaced ESLint in #260. `typescript-eslint` did not install with TypeScript 7, and Oxlint does not use the `typescript` package. The config turns on the same rules as the three ESLint presets that the project used before: `@eslint/js` recommended, `typescript-eslint` recommended, and `eslint-plugin-react-hooks` recommended. Each rule keeps its old severity.
  Code: the whole file
- The config turns on Oxlint's whole `correctness` category (#303). A new Oxlint release can add rules to it. If a new rule finds something, `npm run lint` fails, and you fix the code or add the rule here as an exception. The `rules` list names only the rules from other categories that the old presets used, and the exceptions below.
  Code: `"correctness": "error"`
- Two correctness rules are exceptions. `react/exhaustive-deps` and `react/incompatible-library` are warnings, not errors, as in the old `eslint-plugin-react-hooks` preset. Their advice can be wrong for one effect or one library. The code has no comments, so you cannot turn a rule off for one line. A warning shows in the output but does not stop the lint.
  Code: `"react/exhaustive-deps": "warn"`
- Three old rules have no Oxlint rule. The parser rejects octal numbers in modules, so `no-octal` has nothing to find. `config` and `gating` check the options of the React Compiler, but Oxlint uses fixed options.
  Code: the whole file
- The old ESLint config set rules only for `.ts` and `.tsx` files. The JavaScript scripts got no rules. So Oxlint ignores JavaScript files.
  Code: `"**/*.js", "**/*.mjs", "**/*.cjs"`

### `netlify.toml`

- The website (#45) is a static page in `site/`. Netlify serves it as it is, with no build step.
  Code: the whole file
- Netlify skips the deploy, also for pull request previews, when `site/` and this file did not change since the last build. An exit code of 0 skips the deploy. Any other code builds. When there is no cache, `CACHED_COMMIT_REF` is the same as `COMMIT_REF`, so it always builds. A failed comparison also builds.
  Code: `ignore = '[ "$CACHED_COMMIT_REF" != "$COMMIT_REF" ] && git diff --quiet "$CACHED_COMMIT...`
- Everything that the page uses comes from this site. It loads no scripts, no fonts, and nothing from other sites.
  Code: `Content-Security-Policy = "default-src 'none'; img-src 'self'; style-src 'self'; base-u...`

### `playwright.config.ts`

- Different macOS builds draw the arrow of a select box differently, by about 34 pixels each. So the screenshots draw select boxes without the arrow.
  Code: `stylePath: "screenshots/screenshot.css",`

### `screenshots/screenshot.css`

- Playwright uses this file only while it takes the screenshots (`stylePath` in `playwright.config.ts`). The app never uses it. Chromium draws the arrow of a select box differently on different macOS builds, by more than the check allows. So the screenshots show select boxes as plain boxes, with no arrow.
  Code: the whole file

### `scripts/benchmark/run.test.ts`

- In a test: the memory is 3 GB, plus 200,000 bytes for each token. 3 GB + 32,768 * 200,000 is about 9.1 GB.
  Code: `const runs = [`

### `scripts/benchmark/run.ts`

- This script measures the local AI models (#8, #285). It summarizes the synthetic meetings in `src-tauri/tests/fixtures/meetings/` with each model, and asks their chat questions. It uses the summary and chat code of the app (the `summary_eval` and `chat_eval` examples), at three lengths. It measures the highest memory use of each summary run.
  - Each run is its own process under `/usr/bin/time -l`. Its maximum resident set size counts the weights of the model, which are mapped from the file, and the buffers of Metal. The peak memory footprint does not count the mapped weights. So the script records the footprint, but does not compare it with the budget.
  - With no models given, it runs every GGUF in `src-tauri/tests/models/`, except the test model.
  - Results go to `docs/benchmarks/YYYYMMDD-models.jsonl` by default. Each summary run adds one line, and each chat answer adds one line with `"kind": "chat"`. Each line has the details of the machine. So runs from many Macs can share one file.
  - At the end, it prints a Markdown report, with a chat table when the file has chat answers. With `--report`, it prints the report for a file that is there already. Files from before #285 have no chat answers, and their report has no chat table.

  ```bash
  npm run benchmark -- [--out results.jsonl] [model.gguf ...]
  npm run benchmark -- --report results.jsonl
  ```

  Code: the whole file
- This is the most memory that the summary model can use during a call on a Mac with 16 GB.
  Code: `export const BUDGET_BYTES = 10 * 1024 ** 3;`
- This counts the mapped weights, the buffers of Metal, and everything else in memory.
  Code: `peak_resident_bytes: number;`
- This is the same, without the mapped weights.
  Code: `peak_footprint_bytes: number;`
- This is the context that the run made, in tokens. One pass makes a context that holds the prompt and the room for the notes. Condensing fills each part to near the context size of the model. So the script uses the context size as the estimate.
  Code: `export function contextUsed(run: Run): number`
- This fits a straight line to the highest memory use against the context used, with least squares. It needs two or more different context sizes.
  Code: `export function fitMemory(runs: Run[]): MemoryFit | null`

### `scripts/build-macos.sh`

- This script builds the signed macOS app and the disk image. When it can, it also notarizes both.
  - It uses the first signing identity from this list:
    1. `APPLE_SIGNING_IDENTITY`, if it is set.
    2. The first "Developer ID Application" certificate in your keychain.
    3. The first "Apple Development" certificate in your keychain.
    4. Ad-hoc signing (`-`). The app runs on this Mac, but macOS asks for the microphone and audio permissions again after each new build.
  - Notarization needs a Developer ID identity and an App Store Connect API key: `APPLE_API_KEY` (the key ID), `APPLE_API_ISSUER` (the issuer ID), and `APPLE_API_KEY_PATH` (the `.p8` file).
  - The script stops before it builds when `APPLE_ID` or `APPLE_PASSWORD` is set. With an Apple ID, Tauri and `notarytool` put the password in the command line, where other processes can read it (#367).
  - `EARSHOT_PROVISIONING_PROFILE` is the path of the provisioning profile. With it, the app gets the keychain entitlement and the profile inside it. A notarized build stops without it, because the app would open the development folder instead of your meetings.
  - The script reads the finished app, and the copy in the disk image, and stops when the entitlement and the profile don't match.
  - Tauri notarizes and staples the app. Then this script signs, notarizes, and staples the disk image, and checks both with Gatekeeper. Without credentials, the build is signed but not notarized, and the script tells you so.

  Code: the whole file

### `scripts/build-whisper.sh`

- This script builds whisper.cpp from source at a pinned commit, together with the C interface in `src-tauri/crates/whisper-sys/native`. The result is one dynamic library: `src-tauri/vendor/whisper/macos-arm64/libearshot_whisper.dylib`. The library has its own copy of ggml, and it makes only the `earshot_whisper_*` functions visible. llama.cpp has a different copy of ggml, which is linked into the app itself. Two copies in one program would clash. In a separate library with hidden names, they cannot. `fetch-native.sh` runs this script. The script skips the build when the library was already built from the same commit and interface.
  Code: the whole file
- The build works on every Apple Silicon Mac, not only on the Mac that built it. `GGML_NATIVE=OFF` does this.
  Code: `cmake -S "$SRC" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release \`

### `scripts/ci/changes.ts`

- Each check has a list of the files that it depends on. Pull requests use these lists. A push to `main` uses them too, except for a check that has its own list in `RUN_WHEN_PUSHED`. A `paths:` filter on `pull_request` would stop the whole workflow, so a required check would never report and would block the merge.
  Code: `RUN_WHEN_CHANGED`
- The two macOS checks have a shorter list for a push to `main`. They already ran for the pull request, on GitHub or on the owner's Mac, and macOS runners are scarce. The list has only the files that a shared cache or the job itself depends on. A pull request can read a cache only from its own runs or from `main`. So a push that changes a cache key must run the job on `main`, or later pull requests lose the cache. When you add a file to a cache key in `rust.yml` or `screenshots.yml`, add it here too.
  Code: `RUN_WHEN_PUSHED`
- Each of the four model tests has a list too. The list comes from the `use` lines of the test, and from what those modules use. It also has the fixtures of the test. An entry covers a module and everything in its folder, so a new file in the module is on the list.
  - A list leaves out a module that the test only compiles. For example, `llm/mod.rs` declares `llm::worker`, which uses `chat`. No model test calls the worker, so `chat` is on no list. `lib.rs` declares every module, but it changes no behavior of a model test, so it is on no list either. The `macos-audio` crate is the one exception: `audio` uses it to capture sound, and the whistle test only compiles that part. The crate stays on the list of that test, because the test covers the rest of the path of the audio.
  - When a test or a module on its list starts to use another module, add that module here. If you forget it, a failure can stay hidden until the Monday run.

  Code: `summarize: [`, `voices: [`, `whisper: [`, `whistle: [`
- All four model tests run when a file that they share changes. `Store` uses the migrations, `marks`, `vocabulary`, and `transcribe/echo`, so those count with the store. The app links or loads the native engines in one process, so a change to `needle-sys` or `whisper-sys` can break any of the four. A change to this script can make a list wrong, so it runs all four when the Rust job runs.
  Code: `everyModelTest`
- The push list for Rust is part of what every model test depends on. So when the Rust job runs on a push to `main`, all four model tests run.
  Code: `sharedRustInputs`
- Some frontend tests read files on the Rust side, such as the command contract, the shared fixtures, `Cargo.lock`, and the model pins. One reads `rust.yml`, `screenshots.yml`, and `macos-checks.yml`. So a change to one of those files also runs the frontend check. The frontend check also typechecks and lints the Playwright files, so a change to them runs it too. When a frontend test starts to read another Rust-side file, add the file here.
  Code: `frontend: [`
- A pull request compares the merge commit with its first parent, the base. A push compares with the commit before the push, which the shallow checkout does not have, so the script fetches it. A push with no earlier commit, a manual run, and a scheduled run run every check.
  Code: `diffBase`
- When Git can't compare the files, the script stops with an error and writes no output. Then the comparing job fails, and so does the workflow. The checks never skip without a sign.
  Code: `git`

### `scripts/ci/mac.ts`

- This script runs the macOS checks of the owner's pull request on the owner's Mac, and sets the `macOS checks` status. A command that only prepares a check, such as a download, is separate from the check. When it fails, that says nothing about the code, so the script sets no status.
  Code: `prepare`
- The script compares the commit with the point where the branch left `main`, also when the pull request targets another branch. That can run more checks than needed, but never fewer.
  Code: `FETCH_HEAD...HEAD`
- With `CI` set, Playwright starts its own server. Without it, Playwright uses any server on the same port, which can belong to another worktree with other files. If port 1430 is busy, the check fails and the script sets a failure. Stop the other server, then run the script again.
  Code: `env: { CI: "1" }`
- The branch can change `package-lock.json` or a native pin. So the script first installs the exact packages and the Rust toolchain, and fetches the crates and the pinned files. A failed download then stops the script before a check can fail because of it.
  Code: `SCREENSHOTS`, `RUST`
- `--examples` covers every example, so a new example with tests needs no change here.
  Code: `cargo test --workspace --examples`
- The script looks at the files and the commit again after the checks, also when a check failed. An edit during the run can cause a pass or a failure that does not belong to the commit.
  Code: `requireSameFiles`

### `scripts/ci/report.ts`

- On the owner's pull requests, GitHub skips the macOS jobs, and a run with a skipped job ends as `success`. So the script must never use those runs. It also sets nothing when the owner and another person have pull requests at the same commit.
  Code: `isFromSomeoneElse`
- The script finds the pull request by its commit. The event of a run from a fork does not name its pull request.
  Code: `readOpenPullRequests`
- A run that waits for the owner's approval has the status `completed` and the conclusion `action_required`. It has not run yet, so it does not count as finished.
  Code: `isFinished`

### `scripts/ci/provisioning.ts`

- A job never got a runner only when it ran zero steps and an annotation says it "was not acquired by Runner". A job that stops at its own `timeout-minutes` ran steps, so it does not count. The rule does not use the conclusion of the job, because GitHub marks such a job `cancelled`, while the run ends as `failure`.
  Code: `neverGotRunner`
- The script reads the jobs of attempt 1 only, because the workflow starts only after attempt 1. **Re-run failed jobs** also re-runs a `cancelled` job.
  Code: `readFirstAttemptJobs`

### `scripts/notices/about.toml`

- This file configures cargo-about for `scripts/generate-notices.sh`. Only the crates that are compiled into the app that ships count: the normal dependencies for the macOS Apple Silicon target. Build and dev dependencies do not ship.
  Code: the whole file
- These are the licenses that a dependency can use. A new dependency with a different license makes the script fail. So someone looks at that license before it ships.
  Code: `accepted = [`

### `scripts/notices/js-notices.mjs`

- This script prints the license notices for the JavaScript packages that ship in the app. The packages that ship are the production dependencies in `package-lock.json`: every package that is not marked `dev`. Dev dependencies, such as Vite, Oxlint, and the test tools, run only during the build and are not bundled. The script reads the license files of each package from `node_modules`, so run `npm install` first. If a package has no license file, you can add one in `scripts/notices/npm-fallback/<package name>/`. The script fails if a package that ships has neither. It also fails if `node_modules` does not match the lockfile.

  ```bash
  node scripts/notices/js-notices.mjs > notices.txt
  ```

  Code: the whole file

### `scripts/signing/check.ts`

- This reads the finished app, not the settings of the build. An app with the keychain entitlement but no profile still starts on a Mac that has the profile installed. So a test on the Mac that built it can't find the mistake.
  Code: `function checkApp(app: string)`
- The build script of `sqlcipher-src` can use OpenSSL without a warning when one of these variables is set.
  Code: `function checkEnvironment()`

### `scripts/upstream/check.test.ts`

- In a test: these are answers recorded from the Hugging Face and crates.io APIs on 2026-10-06. Only the fields that the check reads are kept.
  Code: `const NEEDLE_CHANGED = [`
- In a test: these are recorded from the Cactus repository on 2026-11-30. Only the fields that the check reads are kept. The test also adds a newer folder with no macOS build, and a folder whose name is not a version.
  Code: `const CACTUS_RELEASES = [`

### `scripts/upstream/check.ts`

- This script reports newer versions of what Earshot pins:
  - the Cactus engine and Whistle (`scripts/fetch-native.sh`)
  - the summary models (`src-tauri/src/models/mod.rs`)
  - whisper.cpp (`scripts/build-whisper.sh`)
  - llama-cpp-2 (`src-tauri/Cargo.lock`)

  It prints a Markdown report. When everything is current, it prints nothing. `.github/workflows/upstream.yml` runs it each week:

  ```bash
  node scripts/upstream/check.ts
  ```

  The script reads each pin from the file that sets it. So you never need to change the script when a pin moves. A Hugging Face pin is out of date only when its pinned file changed on `main`. A commit that changes only a README does not count. The Cactus engine is different: upstream puts each version in its own folder, so the check compares the pin with the file of the newest version. `scripts/upstream/reviewed.json` lists upstream versions that someone already looked at and declined. The script does not report them again.

  Code: the whole file
- The link goes to the folder at its commit, because upstream can remove a folder from `main`.
  Code: `const commit = info.lastCommit;`
- This reports a repository when its latest release is newer than the pinned tag. GitHub never picks a prerelease as the latest release.
  Code: `export async function checkRelease(`
- This checks every pin, one request at a time. There are only a few pins.
  Code: `export async function checkAll(`

### `scripts/upstream/pins.ts`

- Some native pins publish each newer version as a release folder. On 2026-11-05 Cactus Compute removed the engine from needle3. Now it publishes the engine as the Cactus engine, in one folder for each version, and sometimes removes the folder of a replaced version. The check looks there, whichever repository the pin names.
  Code: `const NATIVE_RELEASES: Record<string, ReleaseFolders> =`

### `scripts/upstream/network.ts`

- crates.io and GitHub refuse a request that has no user agent.
  Code: `export const USER_AGENT =`
- The range request must get a partial answer. A full answer would download a file of several GB.
  Code: `if (response.status !== 206) {`

### `scripts/upstream/gguf.ts`

- This reads the layer and head counts from the start of a GGUF file. The model check needs them to estimate the key-value cache, and it downloads only the first part of the file. The tokenizer keys come after these counts and hold the whole vocabulary. So the reader stops at the first `tokenizer.` key.
  Code: `if (key.startsWith("tokenizer.")) break;`
- The estimate is for full attention in every layer, with a 16-bit cache. Some models use less: Qwen3.5 has linear attention in most layers, and Gemma 4 has a sliding window. So the estimate is an upper limit. Part 2 of `docs/decisions/process/finding-and-evaluating-models.md` says the benchmark decides for a model near the budget.
  Code: `export function kvCacheBytes(`

### `scripts/upstream/models.test.ts`

- In a test: the listings and the header values are from the Hugging Face API and the GGUF header of `unsloth/Qwen3.5-4B-GGUF`, read on 2026-12-12. The model names that are not real models are invented. Only the fields that the check reads are kept.
  Code: `const QWEN35_HEADER:`

### `scripts/upstream/models.ts`

- This script finds new models for notes and chat, as part 1 and part 2 of `docs/decisions/process/finding-and-evaluating-models.md` say. It prints a Markdown report for the issue "New model candidates". When nothing new passes the filters, it prints nothing, and the workflow closes the issue. Run it like this:

  ```bash
  node scripts/upstream/models.ts
  ```

  Code: the whole file
- The check looks at repositories created since `MODELS_SINCE`, not only in the last week. So a candidate stays in the issue until someone adds it to the `models` list in `reviewed.json`. If a source gets more new repositories than one page holds, the check fails. Then raise `LIST_LIMIT`, or move `MODELS_SINCE` after you review the older candidates.
  Code: `export const MODELS_SINCE =`
- A model in `KNOWN_MODELS` doesn't come back from another publisher. For example, `ggml-org/Qwen3.5-4B-GGUF` has the same weights and quantization as the listed Qwen3.5 4B. A QAT file has its own base model, so it still comes back.
  Code: `const listedBases = new Set<string>();`

### `scripts/upstream/listings.ts`

- The check looks only at GGUF repositories. The app can run only a GGUF file, and a model with no GGUF yet can't be benchmarked.
  Code: `&filter=gguf`

### `scripts/upstream/filters.ts`

- The size limits are a little wider than 2B to 10B, because the record says "about". Gemma 4 E4B counts 7.5B parameters, with its per-layer embeddings.
  Code: `export const MIN_PARAMETERS =`
- A repository passes the original weights filter only when it is a quantization of a model from a listed vendor. A fine-tune, a merge, or an adapter is not the model that the vendor measured. A vendor's own GGUF repository often has no `base_model` tag. Then the base model is its name without `-GGUF`.
  Code: `export function checkOriginalWeights(`
- An estimate up to 20% over the budget passes, with a note. The estimate is an upper limit, so only the benchmark can say that such a model doesn't fit.
  Code: `export const NEAR_BUDGET_BYTES =`
- The chat template filter only checks that the model has a template. Rendering it needs minijinja, which is Rust, so the benchmark renders it.
  Code: `export function checkChatTemplate(`

### `scripts/upstream/runtime.ts`

- The supported architectures come from `llama-arch.cpp` at the llama.cpp commit that the locked `llama-cpp-2` bundles. So the list moves with the pin, and nobody has to update it.
  Code: `export async function readRuntime(`

### `scripts/upstream/modelReport.ts`

- GitHub refuses an issue body longer than 65,536 characters. The rejected list grows each week, so the report shows only the newest ones.
  Code: `export const REJECTED_SHOWN =`

### `scripts/upstream/update-issue.sh`

- Both jobs in the upstream workflow keep one issue current in the same way. The script edits the open issue with that title, or makes one. When the report is empty, it closes the issue.
  Code: the whole file

### `site/styles.css`

- This is the style of the Earshot Notes website. It uses only system fonts, because the site loads nothing from other domains.
  Code: the whole file
- This is the violet of the icon, made darker for text and controls, so the contrast meets WCAG AA.
  Code: `--accent: #5b21b6;`

### `src-tauri/Cargo.toml`

- Debug information for crates from other people fills most of `target/debug`, and you rarely need it. So those crates get none. Crates in this workspace keep full debug information, for backtraces and the debugger.
  Code: `[profile.dev.package."*"]`

### `src-tauri/Entitlements.plist`

- The build uses the hardened runtime. Without this entitlement, macOS gives the app a silent microphone and shows no error.
  Code: `<key>com.apple.security.device.audio-input</key>`

### `src-tauri/icons/source/draw-icon.swift`

- This script draws the Earshot Notes app icon: white arcs of a sound wave on a violet gradient. The shape is the rounded square of the macOS icon grid: 824 points, with margins of 100 points, on a canvas of 1024 x 1024.
  - To make every icon size again, run these commands. Then delete the `android` and `ios` folders and `64x64.png`, which `tauri icon` also writes. The app does not target them.

    ```bash
    swift src-tauri/icons/source/draw-icon.swift src-tauri/icons/source/icon.png
    ```

    ```bash
    npx tauri icon src-tauri/icons/source/icon.png
    ```

  - The arcs come from the SVG layer of the Icon Composer document. The outline comes from the transparent parts of `Earshot-1024.png`, which Icon Composer exported from that document. So the corners match the shape from Apple exactly. macOS 26 puts an icon on a gray background when its shape does not match.

  Code: the whole file
- In the exported image, the arcs go from x 152 to 872, and from y 156 to 868 (from the top).
  Code: `let arcs = glyph()`

### `src-tauri/icons/source/draw-tray-icons.swift`

- This script draws the menu bar icons. They are the sound wave arcs of the app icon, as black template images. macOS changes their color to match the menu bar. The icon for a recording adds a filled dot. Each image is 36 x 36 pixels, which is two times the size of an 18-point menu bar icon. To make them again, run:

  ```bash
  swift src-tauri/icons/source/draw-tray-icons.swift src-tauri/icons/tray
  ```

  Code: the whole file
- This is the thinnest line that the arcs get, in the units of the SVG. The outer arcs of the app icon are thinner (1 to 1.5), and they disappear at the size of the menu bar. The inner arcs do not change, because thicker inner arcs would close the gaps between them.
  Code: `let minimumStroke = 2.0`
- The SVG is white. The script uses it as a mask, so the template is black.
  Code: `ctx.saveGState()`

### `src-tauri/src/tests_in_ci.rs`

- `rust.yml` names each test in `src-tauri/tests/`. So a new test file would never run in CI if someone forgot to add it. This test asks Cargo for its test targets and compares them with the names in the workflow. It covers the other workspace crates too. It is a Rust test because the Rust job runs for every change in `src-tauri/`, and the frontend job does not.
  Code: `the_rust_workflow_runs_every_integration_test`
- Each model test must have an output, a condition, and a command with its own name. A copied line with the wrong name would skip the wrong test.
  Code: `each_model_test_in_the_rust_workflow_has_its_own_condition`
- The steps for all the other tests must stay as they are, with no condition.
  Code: `the_rust_workflow_always_runs_the_other_tests`

## Decisions

### How to check the command names

#### Context

The window talks to the Rust core through Tauri commands and events. `src/lib/api/` writes each command name, each argument name, and each event name by hand. The Rust code has the same names in its own place. Nothing compared the two lists.

The frontend tests use the fake backend in `src/testing/fakeBackend.ts`. The fake uses the names from `src/lib/api/`. So when a name changed on the Rust side only, every Rust test and every frontend test still passed. The app then failed when it ran, with an "unknown command" error or a missing argument.

[#301](https://github.com/tapresle/Earshot-Notes/issues/301) gave two options:

1. **Make the TypeScript from the Rust code.** A tool such as `tauri-specta` or `ts-rs` writes the types and the command calls. This also checks the payload shapes. But it adds a new dependency, and it changes how every command and type is written.
2. **Add a contract test.** A Rust test writes the names to a JSON file. A frontend test compares the file with `src/lib/api/`. This adds no dependency.

#### Decision

Use option 2.

The Rust test writes `src-tauri/ipc-contract.json`. The file has each registered command with the argument names that the window must send, and each event name that the core emits. Tauri changes snake_case argument names to camelCase, so the file has the camelCase names. It leaves out the arguments that Tauri fills in itself, such as `State`, `AppHandle`, and `Window`.

The names come from these places:

- **Commands:** `lib.rs` lists each command one time, in `registered_commands!`. That macro makes the Tauri handler and the list for the test from the same lines, so the two can't be different.
- **Arguments:** the test reads each command's function in `src-tauri/src/commands/`. It stops with an error when it can't find or read a function. It also stops when a command has options in `#[tauri::command(...)]`, because an option such as `rename_all` changes the names the window sends.
- **Events:** each event name is a constant in `src-tauri/src/events.rs`. A second test fails when code emits an event with a string instead of a constant.

When the file is out of date, the Rust test fails and tells you to run `EARSHOT_UPDATE_CONTRACT=1 cargo test contract` in `src-tauri/`. Commit the new file.

The frontend test, `src/lib/api/contract.test.ts`, reads the file and each `.ts` file directly in `src/lib/api/`, except the `*.test.ts` files. So put API calls only in those files, and put test helpers in files named `*.test.ts` or outside the folder. It fails in these cases:

- `src/lib/api/` calls a command that the file doesn't have.
- `src/lib/api/` sends arguments that are different from the ones in the file.
- The file has a command that `src/lib/api/` never calls. To keep a command like that, add it to `NOT_CALLED_BY_API` with a reason.
- `src/lib/api/` listens for an event that the file doesn't have.
- The test can't read an `invoke` or `listen` call in `src/lib/api/`.
- `api` does not have exactly one function for each `invoke` and `listen` call. For example, two files give `api` the same key. `index.ts` builds `api` with a spread, which keeps only the last one, so a function would go missing without an error. The test also fails when a function in `api` makes no call, or two.

So when a name changes on one side only, CI fails on one side or the other.

#### Consequences

- The check doesn't cover payload shapes. A changed field name inside a value that a command returns, or inside an event's payload, still passes. Option 1 would catch that. Choose it later if payload bugs become a problem.
- The check covers only `src/lib/api/`. The fake backend in `src/testing/fakeBackend.ts` can still use a different name. A frontend test that calls that command through the fake then fails, because the fake has no handler for the name that `api` sends.
- The argument reader is simple text matching, not a Rust parser. It is enough for the way commands are written today. If it can't read a new command, it fails with the file and the command name. It never skips the command.

### When the macOS jobs run

A pull request that the owner did not open runs the Rust and Screenshots jobs when their files change. For the owner's pull requests, see [Where the macOS checks of a pull request run](#where-the-macos-checks-of-a-pull-request-run). A push to `main` runs them only when it changes a file that a shared cache or the job itself depends on. Both run every Monday, and by hand before each release ([#405](https://github.com/tapresle/Earshot-Notes/issues/405)).

Options:

1. Run them on every push that changes their files. About one third of the runs were pushes to `main`, and 48 of the last 60 merges had the same files as their pull request.
2. Never run them on a push. Then a change to a cache key saves no cache on `main`, and pull requests lose the shared cache.
3. Use a shorter list for pushes. This is the decision. It keeps the shared cache and uses fewer macOS runners.

### When each model test runs

Four Rust tests run a real model: `summarize`, `voices`, `whisper`, and `whistle`. When the Rust job runs in CI, each one runs only if a file on its own list changed. A change to a file that all four depend on runs all four. The Monday run and **Run workflow** also run all four. The job always runs every other Rust test ([#406](https://github.com/tapresle/Earshot-Notes/issues/406)).

Options:

1. Run all four each time the Rust job runs. They take about 3 minutes of the job, also when a change can't affect them.
2. Use one list for all four. The estimate in #406 looked at 85 Rust commits. 61 of them changed a file on such a list, so each of those would run all four.
3. Use one list for each test. This is the decision. It saves more time, because a change runs only the tests that have the changed file on their lists. The estimate in #406 was an average saving of about 60 seconds for each of the 85 commits.

The risk is a list that misses a file. The test is then skipped, and a failure can stay hidden until the Monday run. This risk is acceptable, because the Monday run and the manual run before each release run all four.

### Where the provisioning profile comes from

`scripts/build-macos.sh` reads the path of the profile from `EARSHOT_PROVISIONING_PROFILE`. It takes the team ID and the keychain group from the profile, and writes the entitlements and the Tauri settings for that build into `src-tauri/target/signing/`. The profile, its path, and the team ID are not in the repository. `src-tauri/Entitlements.plist` stays without the keychain entitlement, because macOS stops an app that has it but no profile.

Options considered:

- **The profile in the repository.** It holds no secret, but it names the account of the owner, and a build by someone else can't use it.
- **The entitlement in `Entitlements.plist`.** Then each build without the profile would not start.
- **A search for an installed profile.** The build could then take the wrong one without a message.

### Where the macOS checks of a pull request run

The owner's Mac checks the owner's pull requests, through `npm run ci:mac`. GitHub's Macs check all others. Both set the status `macOS checks`, which `main` requires ([#464](https://github.com/tapresle/Earshot-Notes/issues/464)).

GitHub does not have enough Apple Silicon Macs. From 2026-12-23 to 2026-12-28, 74 of 161 finished macOS jobs never got a runner. Of 45 second attempts, 22 also got none.

Options:

1. Keep every check on GitHub's Macs, with more retries. Each retry can wait 15 minutes for a runner and get none.
2. Make the owner's Mac a self-hosted runner. The repository is public, so a pull request from a fork could then run its code on that Mac.
3. Stop requiring the macOS checks. Then a broken pull request can merge.
4. Run the checks with a script on the owner's Mac, and require one status. This is the decision.

The risks:

- The owner's Mac has macOS 27, and the hosted Rust job has macOS 26, the oldest version that the app supports. A problem only on macOS 26 appears in the Monday run or before a release.
- The script tests the branch, not its merge with `main`.
- The script runs the code of the branch on the owner's Mac. So the owner never runs it on a pull request from a fork.
- A fork can fake a pass with a job named `macOS checks`. It can't merge, so the owner reads workflow changes from other people before a merge.

## Changes

- 2026-12-13: Added "How to check the command names".
- 2026-12-16: Merged from `20261202-build-and-tooling-notes.md`, `20261213-command-contract-test.md`.
- 2026-12-25: Added "When the macOS jobs run".
- 2026-12-25: Added "When each model test runs".
- 2026-12-27: Added "Where the provisioning profile comes from".
- 2026-12-29: Added "Where the macOS checks of a pull request run".
