# Long-meeting chat retrieval experiments

Measured December 20, 2026, for [#376](https://github.com/tapresle/Earshot-Notes/issues/376). The [post-#296 baseline](20261220-chat-retrieval-baseline.md) describes the machine, runtime, and original evaluation. These experiments use synthetic meeting content only and don't change the chat prompt, the citation format, or the model registry.

## Source intent and allocation

Compared three selectors on the office-move fixture, with speech-recognition noise and 120 minutes of transcript. Ran each listed model at its registry limit and again with a 2,048-token context. The [120 raw answers](20261220-chat-retrieval-focused.jsonl) include three target questions and two unchanged controls per run.

1. **Before:** Search words from the question as written.
2. **Intent only:** Recognize wording about what the note-taker listed or wrote. Add the same search term used for an explicit notes question, keeping every other query word.
3. **Candidate:** Keep that intent signal on notes only. Don't treat words about writing or listing as transcript evidence, but use the other part of a compound question to find transcript evidence. If no result fits with its neighbors, retry with one matching line by itself.

The three scores in each result cell are for "What topics did I list?", "Which subjects did I write down?", and "What did I jot down, and who is booking the movers?", respectively. The maximum scores are 3, 3, and 4.

| Model | Context | Before | Intent only | Candidate |
| --- | ---: | --- | --- | --- |
| Qwen3.5 4B | 32,768 | 0 / 0 / 1 | 3 / 2 / 1 | 2 / 2 / 1 |
| Qwen3.5 4B | 2,048 | 0 / 0 / 1 | 3 / 3 / 1 | 2 / 2 / 1 |
| Gemma 4 E4B | 32,768 | 0 / 0 / 1 | 3 / 3 / 4 | 3 / 3 / 3 |
| Gemma 4 E4B | 2,048 | 0 / 0 / 1 | 3 / 3 / 4 | 3 / 3 / 3 |
| Ministral 3 8B | 16,384 | 0 / 0 / 1 | 0 / 3 / 4 | 3 / 3 / 4 |
| Ministral 3 8B | 2,048 | 0 / 0 / 1 | 0 / 3 / 3 | 3 / 3 / 4 |
| Qwen3.5 9B | 32,768 | 0 / 0 / 1 | 3 / 3 / 3 | 3 / 3 / 4 |
| Qwen3.5 9B | 2,048 | 0 / 0 / 1 | 0 / 3 / 4 | 3 / 3 / 4 |

- For the two notes-only questions, the candidate sends exactly the three notes passages at both context sizes. On both questions, Qwen3.5 4B writes "moving date" where the scorer expects "move date". It does name all three topics and cite all three passages. The table retains the unadjusted scores.
- For the compound question, the candidate sends three notes passages and eleven transcript lines at both sizes. Qwen3.5 4B still answers the movers part but attributes transcript content to the notes. Adding an explicit source hint to that question in a separate 2,048-token Qwen3.5 4B run still scored one of four facts. This is a remaining generation failure, not evidence that the notes were omitted.
- The two controls retain byte-identical answers, citations, and refusal status across all eight model and context combinations.
- The single-line fallback has deterministic tests for a line that fits without its neighbors. For a mixed-source question, a stronger transcript match can fit on its own before a weaker match takes the remaining budget. Tests cover both explicit and implicit notes wording and check that the total doesn't exceed the budget.
- After review, re-ran the five questions and a sixth with the clauses reversed: "Who is booking the movers, and what did I jot down?" The [48 final answers](20261220-chat-retrieval-final-focused.jsonl) match the pre-budget-adjustment run exactly. Both clause orders send the same 14 sources at both context sizes, but the models answer the reverse order less completely. Ministral finds two of the four expected facts in that order; the other models find one.

To prepare the focused fixture from `src-tauri/`, replace the original question list with the checked-in [focused questions](../../src-tauri/tests/fixtures/chat-retrieval/office-move-questions.json):

```sh
jq --slurpfile questions tests/fixtures/chat-retrieval/office-move-questions.json \
  '.questions = $questions[0]' tests/fixtures/meetings/office-move.json \
  > "$TMPDIR/office-move-intent.json"
```

Run `chat_eval` as in the baseline with `--noisy --pad 120 --json`, that fixture, and each context in the table. For the six-question rerun, add a copy of the compound question with the clauses reversed and keep its expected facts and citations.

## Regression comparison

Reran the 150 Qwen3.5 4B questions across the original, one-hour, and two-hour fixtures. The [regression run](20261220-chat-retrieval-regression.jsonl) uses the revised notes and history rules, before the final budget adjustment. Compared with the post-#296 baseline, 149 answers, their source counts, their citation scores, and their refusal status are identical. The two-hour follow-up is the only change: it adds one fact and one correct citation and removes one false refusal. Totals are 156 of 165 facts, 183 of 233 right citations, eight of 18 exact refusals on unanswerable questions, and zero of 132 false refusals. The four forbidden matches are unchanged.

The last budget change affects only multi-part notes questions and doesn't change any of the 48 focused results. The only original benchmark question in that path was the [casual-tasks notes question](20261220-chat-retrieval-budget-control.jsonl). Rerunning it at all three lengths on the final build produced the same answers, source counts, and scores. It still misses the beta date, even when the entire meeting fits.

## Follow-up without a topic

In the noisy two-hour casual-tasks meeting, all four models previously received zero sources for "What is he asking them?" and returned the refusal sentence. The final candidate uses the most recent question's search terms when the follow-up has a back-reference and no topic. It sends seven sources to each model, without changing the question in the prompt.

Qwen3.5 4B, Qwen3.5 9B, and Ministral 3 8B all recover the expected fact and cite supporting evidence. Gemma 4 E4B cites the correct evidence and reports that Kofi plans to ask legal, but still omits what he is asking about. See the [eight raw answers](20261220-chat-retrieval-follow-up.jsonl). The casual-tasks question about the beta date is a separate case: it misses that item even with the whole meeting in context.

## Questions about the opening

Tested Qwen3.5 4B on a [synthetic meeting](../../src-tauri/tests/fixtures/chat-retrieval/opening.json) that approves Friday in the opening and moves the launch to Monday at the end. No earlier chat question names the topic. Compared the retrieval changes above with and without the opening filter, at 2,048 and 32,768 tokens, using `--noisy` and no `--pad`. The reversal happens at either eight minutes or two hours.

At 2,048 tokens in the two-hour meeting, the old search sent only two sources for each of the three opening questions. None had a supporting citation and one attributed the Monday reversal to the opening. With the filter, all three questions cite Friday and none mentions Monday, including the version without a comma. At 32,768 tokens, the old answers were already correct; the filter reduces the material sent from 261 sources to 27, while retaining correct answers and citations.

The eight-minute meeting already scored correctly. The filter sends six opening sources rather than all ten, excluding the reversal. The control question asking for the final date gives the same answer and citation in all four length and context combinations. See the [32 raw answers](20261220-chat-retrieval-opening.jsonl).

To reproduce the transcript load while preserving the original timestamps, from `src-tauri/`:

```sh
jq '.segments = (.segments[0:3] + [range(1;120) | ["them", . * 60000, "Inventory counts are unchanged. The support queue is quiet and all routine checks are complete."]] + .segments[3:]) | (.segments | length - 1) as $reversal | .questions[2].cite = [$reversal]' \
  tests/fixtures/chat-retrieval/opening.json > "$TMPDIR/opening.json"
```

## Beginning, middle, and end

Tested the expanded filter with Qwen3.5 4B on a [two-hour fixture](../../src-tauri/tests/fixtures/chat-retrieval/timeframes.json) that approves Friday near the start, moves the launch to Saturday halfway through, and settles on Monday at the end. None of the three timeframe questions gives a topic or uses chat history. Added one routine status line per minute from minute 1 to 119, preserving the decisions at their original timestamps. Ran before and after at 2,048 and 32,768 tokens, with `--noisy` and no `--pad`.

- At 2,048 tokens, the old search refused all three timeframe questions without sending a source. The expanded filter returns Friday, Saturday, and Monday, with a supporting citation for each.
- At 32,768 tokens, the old search sends all 272 sources for each question. The expanded filter sends 20, 27, and 22 respectively and keeps the right answer and citation for each period. The end answer no longer brings in the earlier Friday decision.
- The ordinary question about the final launch day produces the same answer, citations, and source count before and after at both context sizes. See the [16 raw answers](20261220-chat-retrieval-timeframes.jsonl).

This filter recognizes common relative phrases for a single period. It does not parse arbitrary time ranges. Comparisons between named periods use normal search rather than silently narrowing to one period.

## Semantic retrieval probe

This is a qualitative check on one Mac, not a reproducible benchmark. No ranked output was committed with this report.

Tested macOS `NLEmbedding.sentenceEmbedding(for:)`, English revision 1, in a Swift process with network access denied. Ranked the 31 original office-move sources by ascending cosine distance to each question. No model download, prompt, or padding was involved in this probe.

- None of the three notes passages reached the top five for either notes-only wording. None reached the top five for the compound question either. The scheduler's supporting transcript lines also missed the top five for the movers-only control.
- For the unanswerable landlord question, the top result was the Harbor Street versus Elm Court note. It names the place but does not answer the question. Ranking by similarity alone doesn't supply a refusal rule.
- The contextual embedding API reported local English assets on this Mac. That is an availability check, not a relevance comparison and not a guarantee for a clean install.

The candidate uses the measured source-intent path. The embedding probe is too narrow to rule out other semantic methods, but it does not support adding this one to source selection.
