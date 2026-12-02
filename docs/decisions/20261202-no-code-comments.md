# Ban code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

On 2026-12-02 the codebase held 1,699 comment blocks, about 2,600 lines, across 161 files. Each block was put in one of four categories:

| Category | Blocks | What it was |
| --- | --- | --- |
| Tautology | 1,172 | Repeats what the code already says, such as a doc comment that restates a function's name. |
| Decision record | 394 | Documents a non-obvious decision: a measurement, a platform quirk, or why one approach beat another. |
| Excuse | 41 | Justifies a workaround that should be fixed instead, such as a value kept in sync with another file by hand. |
| Stale | 23 | Describes code that has since changed, such as a module summary written before the module grew. |

Comments let a workaround stay in place because it's explained, and an explained workaround gets copied. They also go stale without failing any check.

## Decision

Code has no comments. Names, types, and tests carry what a comment would have said.

- Tautologies and stale comments are deleted.
- Each excuse is deleted, and the workaround it justified is tracked as a GitHub issue labeled `comment-excuse`.
- Decision records move to notes in this folder, one per area of the app, named `20261202-<area>-notes.md`. Each entry names the file and the line of code it described.
- The comment check (`scripts/comments/check.ts`, run by `npm run lint`) keeps the count from growing.

These comments stay, because the code needs them where they are:

- `// SAFETY:` comments on Rust `unsafe` code. The invariant has to sit next to the code that relies on it.
- The C headers `src-tauri/crates/macos-audio/native/audio_tap.h` and `src-tauri/crates/whisper-sys/native/earshot_whisper.h`. They're the contract between the native code and its Rust bindings.
- Tool directives: `// @vitest-environment` and `/// <reference types="..." />`.
- The version after a pinned commit SHA in a workflow's `uses:` line, such as `# v7.0.1`. Dependabot updates it, and **Continuous integration** in `AGENTS.md` requires it.

## The ratchet

`scripts/comments/baseline.json` records the comments each file may still have, beyond the exemptions. The check fails when a file has more comments than its baseline, and when it has fewer, so the baseline only shrinks. After you remove comments, run `node scripts/comments/check.ts --update` to lower the baseline. Never raise a count by hand to make the check pass.

The `/delete-comments` Claude Code skill (`.claude/skills/delete-comments/`) repeats the categorization, for the whole codebase or only the files a branch changes.

## Consequences

- A reader learns why code is shaped the way it is from these notes, the pull request, and the issue it links, not from the code.
- The notes describe code as it was. A change to the code that a note describes updates or removes the note in the same change.
- Contracts that comments used to state, such as "blocks, so don't call it on the main thread", should move into names and types over time.
