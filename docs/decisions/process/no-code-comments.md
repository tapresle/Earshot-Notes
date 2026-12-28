# Code comments

## Decisions

### Comments in code

#### Context

On 2026-12-02 the code held 1,699 comment blocks, about 2,600 lines, in 161 files. Each block went into one of four categories:

| Category | Blocks | What it was |
| --- | --- | --- |
| Tautology | 1,172 | It says again what the code already says, such as a doc comment that repeats the name of a function. |
| Decision record | 394 | It explains a decision that is not clear from the code: a measurement, a problem of a platform, or why one approach was better than another. |
| Excuse | 41 | It explains a workaround that should be fixed instead, such as a value that someone must keep the same as a value in another file. |
| Stale | 23 | It describes code that has changed since, such as a summary of a module from before the module grew. |

When a comment explains a workaround, the workaround stays. Then people copy it. Comments also go out of date, and no check fails when they do.

#### Decision

The code has no comments. Names, types, and tests tell what a comment would have said.

- Tautologies and stale comments are deleted.
- Each excuse is deleted. Its workaround gets a GitHub issue with the label `comment-excuse`.
- Decision records move to notes in the area files in `docs/decisions/`, one file for each area, such as `features/chat.md` (see **Decision records** in `AGENTS.md`). Each note first explains, in plain words, what you see and why. A `Code:` line at the end of the note gives the line of code that the note is about. The heading above the note gives the file. A note about a whole file says `Code: the whole file`. A note about the end of a file says `Code: end of the file`. A note about a test starts with "In a test:".
- The comment check (`scripts/comments/check.ts`, which `npm run lint` runs) stops the count of comments from growing.

These comments stay, because the code needs them where they are:

- `// SAFETY:` comments on Rust `unsafe` code. The rule that makes the code safe must be next to the code that depends on it.
- The C headers `accessibility.h`, `audio_tap.h`, and `keychain.h` in `src-tauri/crates/macos-audio/native/`, and `src-tauri/crates/whisper-sys/native/earshot_whisper.h`. They are the contract between the native code and its Rust bindings.
- Tool directives: `// @vitest-environment` and `/// <reference types="..." />`.
- The version after a pinned commit SHA in the `uses:` line of a workflow, such as `# v7.0.1`. Dependabot updates it, and **Continuous integration** in `AGENTS.md` requires it.
- The comments in migrations `0001` to `0007`. A shipped migration must never change, so nobody can remove them. The check lists the seven files by name. A comment in any other migration fails.

The check also reads SQL, `.plist`, and `.gitignore` files. In a `.gitignore` file, only a line that starts with `#` is a comment.

#### The ratchet

`scripts/comments/baseline.json` records how many comments each file can still have, in addition to the exemptions. The baseline is empty now, so a new comment in a file that the check reads always fails. The check fails when a file has more comments than its baseline. It also fails when a file has fewer. So the baseline can only go down. After you remove comments, run this command to lower the baseline:

```bash
node scripts/comments/check.ts --update
```

Never raise a count by hand to make the check pass.

The `/delete-comments` Claude Code skill (`.claude/skills/delete-comments/`) does the sort into categories again, for the whole code or only for the files that a branch changes.

#### Consequences

- To learn why code has its shape, a reader uses these notes, the pull request, and the issue that it links. The code does not tell them.
- The notes describe the code as it was. When a change alters the code that a note describes, the same change updates or removes the note.
- Over time, rules that comments used to state should move into names and types. An example is "this waits, so do not call it on the main thread".

## Changes

- 2026-12-02: Added "Comments in code".
- 2026-12-16: Merged from `20261202-no-code-comments.md`.
- 2026-12-16: Notes moved from dated notes files to area files (#346).
- 2026-12-27: Changed "Comments in code": the check also reads SQL, `.plist`, and `.gitignore` files. The seven shipped migrations that have comments are exempt, because a shipped migration must not change (#425).
