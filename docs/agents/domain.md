# Domain docs

This file tells the engineering skills how to read the domain docs of Earshot Notes.

## Read these first

- `CONTEXT.md` at the root, when it exists. It is the glossary.
- `docs/decisions/`: one area file for each part of the code or the process, in `architecture/`, `features/`, and `process/`. The short decisions are in `log.md`. An area file has up to three parts: notes about the current code, the decisions for the area, and a log of changes. Read the area file for the code you change. Code has no comments, so these notes hold the reasons. [`docs/decisions/README.md`](../decisions/README.md) explains the format of an area file.

When a file does not exist, continue. Do not report its absence. The `/domain-modeling` skill creates `CONTEXT.md` when a term gets a definition.

## Where new records go

Write a new decision as an entry in the `## Decisions` part of its area file in `docs/decisions/`, never as a separate file and never in `docs/adr/`. Add a line for it to the `## Changes` part of that file. Add a short decision that fits no area file to `docs/decisions/log.md` as `YYYYMMDD: Decision. Why.` **Decision records** under **Conventions** in `AGENTS.md` has the full rules.

## Use the glossary's words

When you name a domain concept, use the term from `CONTEXT.md`. Do not use a synonym that the glossary avoids. When the concept is not in the glossary, either the term is new to the project, or the glossary has a gap. Note a gap for `/domain-modeling`.

## Report conflicts with decisions

When your output contradicts a decision or a note in an area file, say so clearly. Name the file and why it is worth a new look. Do not override it silently.
