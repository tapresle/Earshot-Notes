# Domain docs

This file tells the engineering skills how to read the domain docs of Earshot Notes.

## Read these first

- `CONTEXT.md` at the root, when it exists. It is the glossary.
- `docs/decisions/`: the decision records (`YYYYMMDD-short-title.md`), the short decisions in `log.md`, and the notes file for each area of the code (`YYYYMMDD-<area>-notes.md`). Read the notes file for the area you change. Code has no comments, so these notes hold the reasons.

When a file does not exist, continue. Do not report its absence. The `/domain-modeling` skill creates `CONTEXT.md` when a term gets a definition.

## Where new records go

Write new decision records in `docs/decisions/` as `YYYYMMDD-short-title.md`, not in `docs/adr/`. Add short decisions to `docs/decisions/log.md` as `YYYYMMDD: Decision. Why.`

## Use the glossary's words

When you name a domain concept, use the term from `CONTEXT.md`. Do not use a synonym that the glossary avoids. When the concept is not in the glossary, either the term is new to the project, or the glossary has a gap. Note a gap for `/domain-modeling`.

## Report conflicts with decisions

When your output contradicts a decision record or a notes file, say so clearly. Name the file and why it is worth a new look. Do not override it silently.
