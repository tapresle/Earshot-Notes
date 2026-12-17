# Decision records

This folder holds the decisions about Earshot Notes and the notes that explain its code. **Decision records** under [Conventions in `AGENTS.md`](../../AGENTS.md#conventions) has the full rules. When this page and `AGENTS.md` do not agree, `AGENTS.md` is correct.

## Contents

An area is a part of the code or a process. Each area has one area file. The name of an area file has no date, because the file changes over time.

- `architecture/` holds the areas about how the app is built.
- `features/` holds the areas about something the user sees.
- `process/` holds the areas about how the project works.
- `log.md` holds the short decisions that fit no area file, one line each, as `YYYYMMDD: Decision. Why.`

## Parts of an area file

An area file has up to three parts, in this order. A part that has no content yet is not in the file.

1. `## Notes` holds the notes. They explain the current code in plain words. They replace code comments ([Comments in code](process/no-code-comments.md#comments-in-code)).
2. `## Decisions` has one entry for each decision. The `###` heading of an entry names the question that the entry answers. It has no date.
3. `## Changes` keeps the history of the decisions, oldest first, with a date on each line.

## Note format

A `###` heading names the file. A note first explains what the code does and why. The `Code:` line at the end of the note names the function, type, or line that the note is about. When you change that code, update or remove its note in the same change.

A `Code:` line can be older than the code. When you cannot find the line, search for a name in it.
