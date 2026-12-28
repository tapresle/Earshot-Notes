---
name: delete-comments
description: Remove code comments from Earshot Notes. Categorizes each comment as a tautology, stale, an excuse, or a decision record; deletes it; files an issue for each excuse; moves each decision record into the notes of its area file in docs/decisions; then lowers the comment baseline. Use when asked to delete or clean up comments, for the whole codebase or only the files the current branch changes.
argument-hint: "[--changed | <path> ...]"
---

# Delete comments

Earshot Notes bans code comments (`docs/decisions/process/no-code-comments.md`). `npm run lint` runs `scripts/comments/check.ts`, which fails when a file's comment count differs from `scripts/comments/baseline.json`. This skill removes comments that are still counted and lowers the baseline.

## 1. Choose the scope

List the counted comments, one per line as `file:line: text`. The check leaves out the exempt comments (`SAFETY` comments, the native C headers, tool directives, pinned action versions, and the comments in migrations `0001` to `0007`), so they never appear.

- With `--changed`, only the files the current branch changes:

  ```bash
  node scripts/comments/check.ts --list --changed main
  ```

- With paths, only those files:

  ```bash
  node scripts/comments/check.ts --list src/features/chat src-tauri/src/chat/answer.rs
  ```

- With no argument, the whole codebase:

  ```bash
  node scripts/comments/check.ts --list
  ```

If the list is empty, say so and stop.

## 2. Categorize each comment

Read each comment with the code around it, and put it in exactly one category:

| Category | Test | Example |
| --- | --- | --- |
| Tautology | The code already says it: the name, the type, or the next line. | `/// Deletes every kept recording.` above `fn delete_all_recordings` |
| Stale | It describes code that has since changed. | A module summary that says "using the system's default input device" after the module learned to use a chosen device |
| Excuse | It explains a workaround that the code should fix instead, often a value kept in sync by hand, a timing assumption, or a dependence on field order. | `// Matches MAX_QUESTION_CHARS in chat/job.rs.` |
| Decision record | It records a non-obvious decision that the code can't express: a measurement, a platform quirk, or why another approach failed. | `// One more thread than cores makes the model run about 80 times slower.` |

Treat adjacent line comments as one comment. When a comment is both a decision and an excuse, it's an excuse.

Show the user a table of the comments by category, and the `comment-excuse` issues you would file or add to, before you change anything. Wait for their go-ahead unless their request already gave it.

## 3. Act on each category

1. **Tautology and stale:** delete the comment.
2. **Excuse:** delete the comment, and file one GitHub issue per underlying workaround, grouping comments that share a cause. First check `gh issue list --label comment-excuse --state open` and add to a matching issue instead of opening a duplicate. Each issue says what the workaround is, where it is (file and symbol), and what a fix looks like, and has the `comment-excuse` label. Use invented names in examples.
3. **Decision record:** delete the comment, and add its text to the `## Notes` part of the area file for that code, such as `docs/decisions/features/chat.md`, under the `###` heading that names the file. Write the note in plain words that anyone can read: first what the user sees and why, in short sentences, then a second line, indented by two spaces: `` Code: `<the line of code it described>` ``. For a comment about a whole file, write `Code: the whole file`. For a comment at the end of a file, write `Code: end of the file`. Start a note about a test with "In a test:". Do not change what the comment meant. Use the area file that already covers the code. When no area file covers it, create one without a date in its name, in `architecture/`, `features/`, or `process/`, in the same format as the existing area files. Follow **Decision records** under **Conventions** in `AGENTS.md`.

When a deletion leaves a construct a linter now flags, such as clippy's `collapsible_if` once a comment no longer separates two `if` statements, fix the code the way the lint suggests.

## 4. Lower the baseline and verify

1. Run `node scripts/comments/check.ts --update`. It lowers counts and never raises them. If it reports a file with more comments than its baseline, a comment was added: remove it rather than editing the baseline.
2. Run the checks in **Commands** in `AGENTS.md`: `npm run lint`, `npm run typecheck`, `npm test`, and in `src-tauri/`, `cargo fmt --check`, clippy, and `cargo test --workspace`. Deleting comments in `.css`, `.tsx`, or preview files can't change rendering, so the screenshot check is optional unless code changed too.
3. Report how many comments were in each category, the issues filed or updated, the notes changed, and the new baseline total.
