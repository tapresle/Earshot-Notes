# Write summaries in one pass, not two

- **Status:** Accepted
- **Date:** 2026-10-16

## Context

The app writes the notes with one call to the model. The call reads the transcript (`summary_messages`). When the meeting is too long, it reads condensed parts of the transcript instead (`combine_messages`).

Two times, notes left something out. Each time, a fix seemed to be a first pass: a call before the writer that prepares material for it.

- [#70](https://github.com/tapresle/Earshot-Notes/issues/70) tried **extract, then write.** The first pass lists the facts in the transcript. The writer gets that list and the transcript. `summary_eval` measured it with an `--approach extract` option. [#229](https://github.com/tapresle/Earshot-Notes/issues/229) removed that option after this decision.
- [#162](https://github.com/tapresle/Earshot-Notes/issues/162) tried **outline, then write.** The first pass plans the notes. The plan lists the topics in order, the points of the note-taker that the meeting did not discuss, the personal details, and the tasks. The writer gets that plan and the same input. It was the fallback that #162 named, after the prompt changes in [#164](https://github.com/tapresle/Earshot-Notes/pull/164).

## Decision

Keep one pass. Do not add a pass before the notes that plans or extracts. Do not add one to get back specifics, sections, or the points of the note-taker. Fix those gaps in the prompt of the one pass, or use a larger model.

## Evidence

### Extract, then write (#70, 2026-10-08)

Measured on Gemma 4 E4B. Two meetings had 25 specifics in them on purpose ([results](https://github.com/tapresle/Earshot-Notes/issues/70#issuecomment-6050430141)):

- It took twice as long. On the long meeting it took 73 + 74 seconds. One pass took 40 + 32.
- On the long meeting it kept 20 specifics. One pass kept 24.
- It brought back values that speakers had corrected. The extraction lists both values, and the writer cannot tell which value is correct.

### Outline, then write (#162, 2026-10-16)

Measured on Qwen3.5 4B, with `summary_eval`, on all three fixtures. Each fixture ran two ways: as a single pass, and condensed (`--context 8192 --pad 20|30|40`). Each way ran clean, and with `--noisy`. That makes 24 runs for each prompt. Three wordings of the plan were measured against `main` at `f22ef90`:

| Metric | One pass | Plan v2 | Plan v3 | Plan v4 |
|---|---|---|---|---|
| Specifics kept (of 352) | 337 | 335 | 332 | 331 |
| `## Next steps` present (of 24) | 13 | 21 | 22 | 23 |
| Undiscussed hiring point, exact (of 8) | 0 | 0 | 3 | 1 |
| Porto under `## Personal notes` (of 8) | 3 | 4 | 3 | 4 |
| `## Personal notes` in billing-incident or office-move (of 16) | 1 | 3 | 4 | 6 |
| Runs with a padding name as a task owner | 2 | 4 | 4 | 3 |
| "You" plus a third-person verb, such as "You signs" | 0 | 4 | 4 | 1 |

No version invented ticket numbers. No version copied an example from the prompt. With the plan, each summary took about 1.2 to 1.5 times as long to write.

What the notes showed:

- **The plan was right, but the writer did not use it.** In single passes, the plan listed "ask about hiring plan for Q1 (not discussed)". But the notes left it out, or made it a heading, as if the meeting discussed it. In condensed runs, the plan also marked topics as not discussed when the meeting did discuss them.
- **The plan loses what the condensed parts kept.** The condensed parts kept Porto (`found_in_parts` was 18 of 19, and only the hiring point was missing). But most plans made from those parts said that there was nothing personal.
- **A list to fill invites filler.** The plan had a Personal list to fill. So it listed the remark about the weather from the noisy transcript. Then the writer put that remark under `## Personal notes` in work meetings. To filter it out, you would have to tell the model to drop small talk. The summaries keep small talk at every stage.
- **The plan adds its own errors.** Names from the status updates in the padding became owners of tasks. Also, "Me writes" in the plan became "You writes" in the notes.

## Alternatives considered

- **Read the plan in code, and add its points that the meeting did not discuss to the notes:** In condensed runs, the plan marks discussed topics as not discussed. So the code would add lines that are false.
- **More wordings of the plan:** Three wordings moved the counts by one or two, up or down. No wording fixed the hiring point or Porto. Each wording put personal notes into work meetings more often than one pass did.

## Consequences

- One summary takes one call to the model. A condensed meeting takes one call for each part, plus one.
- The plan helped in one real way: `## Next steps` (from 13 to as many as 23 of 24 runs, and from 2 to 6 of 6 single passes). This probably comes from a clear list of tasks for the writer, not from the extra call. So try it as a change to the prompt of the one pass.
- `summary_eval` uses a fixed seed for sampling (`LlamaSampler::dist(1234)` in `src/llm/llama.rs`). So when you run it again, you get the same notes. To measure a change to a prompt, compare more configurations or fixtures. Do not run the same one again.
