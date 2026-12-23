# Chat time questions

Measured December 23, 2026, for [#385](https://github.com/tapresle/Earshot-Notes/issues/385). "Before" is `main` at commit `04e35a6`. "After" is the branch for #385. All runs use Qwen3.5 4B Q4_K_M, Metal, and an Apple M5 Max with 128 GB of memory. The prompt, the sampling, and the citation format did not change.

**Result:** Time words no longer hide the notes or the lines that a question asks for. On the new fixture, facts found go from 7 to 27 of 32. No answer on the earlier fixtures changes.

## New fixture

The [time and notes fixture](../../src-tauri/tests/fixtures/chat-retrieval/time-and-notes.json) has 11 questions. Most have time words but do not ask about one period. Each version ran at the original length and with `--pad 120`, with `--context 32768 --noisy`.

| | Facts found | Right citations | False refusals | Correct refusals |
| --- | ---: | ---: | ---: | ---: |
| Before | 7 of 32 | 6 of 69 | 9 of 20 | 2 of 2 |
| After | 27 of 32 | 27 of 32 | 1 of 20 | 2 of 2 |

See the raw answers [before](20261223-chat-time-questions-before.jsonl) and [after](20261223-chat-time-questions-after.jsonl).

Five facts are still missing:

- **"What did I write in my notes at the start?"** misses one of two notes at each length. The model gets both notes. It reports only the first one, because the question says "at the start".
- **"What did I write in the last few minutes of the call?"** misses both notes at the original length. The model gets the notes and the whole transcript. It answers with the last transcript line of the note-taker instead.
- **"What did we decide at the start?"** refuses with `--pad 120`, before and after. This is correct. The padding puts 30 minutes of status lines before the first decision, so the decision is outside the opening window.

## Earlier fixtures

These are the opening, timeframe, and office-move questions from the [December 20 experiments](20261220-chat-retrieval-experiments.md), at 2,048 and 32,768 tokens. All [34 answers](20261223-chat-time-questions-earlier-fixtures.jsonl) are the same before and after.

## Regression questions

The 150 questions from the [December 20 regression run](20261220-chat-retrieval-regression.jsonl) ran again, at the original length and padded to 60 and 120 minutes. All 150 answers, source counts, and scores are the same: 156 of 165 facts, 183 of 233 right citations, 8 of 18 correct refusals, and 0 of 132 false refusals. The new raw answers are not stored, because they differ only in timing.

This run used a build from before the last wording fixes in #385. Those fixes cannot change it. For each of the 50 distinct questions, `main` and the final code select the same sources at four budgets. None of these questions has a time phrase.
