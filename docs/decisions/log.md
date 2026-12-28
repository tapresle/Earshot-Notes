# Decision log

Short decisions that fit no area file, one line each, as `YYYYMMDD: Decision. Why.` Other decisions are entries in the area files in this folder.

- 20261016: Add the summary reading rules as a continuation of the instructions' last list, not under their own heading. A separate heading made Qwen3.5 4B write only next steps for long, noisy meetings (#161).
- 20261202: Ban code comments, with a ratcheted check, and move decision comments into per-area notes. Comments excused workarounds and went stale without failing a check (see `process/no-code-comments.md`).
- 20261206: Lint the frontend with Oxlint, not ESLint. `typescript-eslint` blocked the update to TypeScript 7, and Oxlint has the same rules without the `typescript` package (#260).
- 20261214: Keep Whisper large-v3-turbo, and add Cohere Transcribe 2 Nano as a third engine marked Beta. Nano was more accurate on noisy call audio, but Whisper stays until the final choice before 1.0 and before the Windows and Linux ports (#282).
- 20261216: Keep decisions in area files without dates in their names. An area file has up to three parts: notes, decisions, and changes. A date in a file name showed the day the file was made, not the day of the decision. Readers find decisions by area (#346).
- 20261217: Agents run `cargo clean --profile dev` before the Rust baseline when `target/debug` is over 20 GB. Cargo never deletes old outputs, which grew to 61 GB, and `cargo-sweep` does not clean the build-dir layout of Rust 1.100 (#363).
- 20261227: Update the website in its own pull request, after the GitHub release is published. Each merge to `main` that changes `site/` publishes the page, so feature pull requests put unreleased features on the live page (#422).
- 20261228: Remove the Beta label from the speaker names in Zoom and Slack and from the voice groups for 1.0.0. They stay off by default, and the release notes keep their known limits. The owner wants 1.0.0 to have no betas (#461).
- 20261228: Release 1.0.0 before the final choice between Whisper and Cohere Transcribe 2 Nano. Nano waits for a sherpa-onnx release that supports it, so the choice no longer blocks 1.0.0. This changes the 20261214 decision. The choice still comes before the Windows and Linux ports (#282, #461).
