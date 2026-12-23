# Chat questions with "not" and "notes"

Measured December 23, 2026, for [#386](https://github.com/tapresle/Earshot-Notes/issues/386). "Before" is `main` at commit `29935a9`. "After" is the branch for #386. All runs use Qwen3.5 4B Q4_K_M, Metal, and an Apple M5 Max with 128 GB of memory. The prompt, the sampling, and the citation format did not change.

**Result:** In a long meeting, a question about your notes gets your notes without unrelated lines, and "not" no longer selects sources. One strict score drops by one fact, because of a different wording.

## New fixture

The [not and notes fixture](../../src-tauri/tests/fixtures/chat-retrieval/not-and-notes.json) has five questions. The [time and notes fixture](../../src-tauri/tests/fixtures/chat-retrieval/time-and-notes.json) from #385 ran again as a control. Both ran at the original length and with `--pad 120`, with `--context 32768 --noisy`.

| Fixture | Version | Facts found | Right citations | Forbidden matches | False refusals | Correct refusals |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Not and notes | Before | 9 of 12 | 8 of 11 | 1 | 1 of 8 | 2 of 2 |
| Not and notes | After | 12 of 12 | 11 of 13 | 0 | 0 of 8 | 2 of 2 |
| Time and notes | Before | 27 of 32 | 27 of 32 | 0 | 1 of 20 | 2 of 2 |
| Time and notes | After | 27 of 32 | 27 of 32 | 0 | 1 of 20 | 2 of 2 |

With `--pad 120`:

- **"What do my notes say?"** found one of two notes and added an unrelated line about a projector. It now finds both notes and nothing else.
- **"What does my note say?"** was refused. It now finds both notes.
- **"Why did we not ship on Friday?"** gives the same right answer from 3 sources instead of 59.

See the raw answers [before](20261223-chat-not-and-notes-before.jsonl) and [after](20261223-chat-not-and-notes-after.jsonl). The 34 opening, timeframe, and office-move answers described in [Chat time questions](20261223-chat-time-questions.md) are unchanged.

## Regression questions

Only 2 of the 50 distinct regression questions select different sources, at three budgets. The two fixtures that contain them ran again at all three lengths: 48 questions. Of these, 46 answers are the same as in the [December 20 regression run](20261220-chat-retrieval-regression.jsonl). Two answers in the two-hour meetings change:

- **"What topics did I list in my notes?"** gets 3 sources instead of 75. It names all three topics and now cites all three notes. Before, it had no usable citation. The scorer counts two of three facts instead of three, because the answer says "moving date" and the scorer expects "move date".
- **"What did I want to cover, according to my notes?"** gets 6 sources instead of 79. Its scores are the same.

| 48 questions | Facts found | Right citations | Forbidden matches | Correct refusals | False refusals |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before | 53 of 60 | 57 of 79 | 2 | 2 of 6 | 0 of 42 |
| After | 52 of 60 | 60 of 82 | 2 | 2 of 6 | 0 of 42 |

See the [48 raw answers](20261223-chat-not-and-notes-regression.jsonl). This run used a build from before the review fixes. The final code selects the same sources for each of the 50 distinct questions at those budgets.
