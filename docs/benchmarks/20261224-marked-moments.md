# Marked moments in summaries

Measured December 24, 2026, for [#395](https://github.com/tapresle/Earshot-Notes/issues/395). The question: can a summary cover what you marked, without the loss of other details? All runs use Qwen3.5 4B Q4_K_M, Metal, and an Apple M5 Max with 128 GB of memory.

**Result:** Not in one pass. Three ways to tell the model about marked lines kept at most a few more marked details, and each one lost more of the other details than it gained. In condensed meetings, marks of 15 and 30 seconds showed no clear gain or loss. So marks do not change summaries. They show in the transcript and in exports only.

## Method

`summary_eval` ran on six synthetic meetings, clean and with `--noisy`:

- **One pass, 48 summaries:** the original length, and `--pad 20`, `--pad 30`, and `--pad 40`.
- **Condensed, 24 summaries:** `--context 8192 --pad 40`, and `--pad 120`.

Each meeting had two to four marks. One mark in each meeting was on small talk. The other marks covered 14 small details in total, such as "twelve parking spots". The tables count these as marked details. Other details are the normal `expect` list of each meeting. The two lists share one detail, "Android 12", so it counts in both.

Each version ran one time for each setup. The sampling seed is fixed, so the same prompt gives the same summary.

The code for the marks is not in the app. It is in the commits of the pull request for #395: `dbc5f13` for the label in the transcript, and `a275480` for the block with the label. The block without the label and the control were temporary builds, and no commit holds them. For the block without the label, the first rule started with "The `<marked>` section repeats the transcript lines that the note-taker marked during the meeting as mattering most."

## A meeting without marks

All 72 summaries were the same on the branch and on `main` (`d49f8b3`), byte for byte. The raw data holds them once, as "no marks". The final code of #395 does not change the summary code at all.

## First run: a label in the transcript

In one pass, each marked line of the transcript started with `[IMPORTANT]`, and a rule told the model to cover those lines. In a condensed meeting, the final pass got the marked lines again, word for word, in a block after the condensed parts. The run compared marks of 15, 30, and 45 seconds before the click.

| One pass, 48 summaries | Marked details, of 112 | Other details, of 704 |
| --- | ---: | ---: |
| No marks | 85 | 630 |
| 15 s | 82 | 596 |
| 30 s | 85 | 600 |
| 45 s | 70 | 580 |

| Condensed, 24 summaries | Marked details, of 56 | Other details, of 352 |
| --- | ---: | ---: |
| No marks | 48 | 331 |
| 15 s | 51 | 332 |
| 30 s | 49 | 333 |
| 45 s | 50 | 322 |

- **One pass:** marks kept no more marked details, and lost others. With 30 s marks, 6 summaries had only **Next steps** and **Personal notes**, compared with 3 without marks.
- **Condensed:** 15 s and 30 s marks made almost no difference. 45 s marks lost 9 other details.
- **The label:** the model wrote `[IMPORTANT]` 6 or 7 times in the condensed summaries of each version. The code removed it.

## Second run: the marked lines in a block

The first run suggested that the label inside the transcript was the problem. So the second run left the transcript unchanged in one pass, and repeated the marked lines in a block after it, with 30 s marks. One version kept the label on the lines. The other had no label, and its rule named the block instead.

The control had no marks. It added one harmless rule to the prompt: "The transcript lines are in the order that people said them." It shows how much the numbers move when the prompt changes in a way that should not matter.

| One pass, 48 summaries | Marked details, of 112 | Other details, of 704 |
| --- | ---: | ---: |
| No marks | 85 | 630 |
| Control | 87 | 653 |
| Block with the label | 93 | 598 |
| Block without the label | 96 | 606 |

- **Chance:** the control kept 23 more other details than no marks. So a difference of about 20 means little.
- **Loss:** the two blocks lost 32 and 24 other details compared with no marks, and 55 and 47 compared with the control. One comparison with no marks can be chance. But in one pass, all five marked versions, in both runs, kept fewer other details (580 to 606) than both versions without marks (630 and 653).
- **Gain:** the blocks kept 8 and 11 more marked details than no marks. That can be chance.

So the place of the marked lines is probably not the main problem. All three forms tell the model that some lines matter most. The model then probably writes less about the rest, although the rule said to keep everything else.

## Limits

- One model, and one run for each setup.
- The second run had no condensed meetings.
- `prompt_tokens` in the raw data counts the prompt without the marked lines.
- Word checks count details. They do not measure if a summary reads well. Only some of the summaries were read in full.
- 30 seconds stays the length of a mark. No run shows that another length is better for a summary, and no run tests which length is best in the transcript.

## A possible next step

A second model call could add only the marked details that a finished summary does not have. The first summary would not change, so marks could not push anything out. Nobody has tried this.

## Raw data

- [First run](20261224-marked-moments-first-run.jsonl): 288 summaries.
- [Second run](20261224-marked-moments-second-run.jsonl): 144 summaries.
