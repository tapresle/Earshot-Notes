# Summaries

## Notes

### `src-tauri/examples/summary_eval.rs`

- This tool summarizes synthetic meetings with a real model. Then it checks which planted specifics are still in the notes (#70). A test cannot judge how good a summary is. So use this tool to compare prompts, sampling settings, and approaches.

  ```bash
  cargo run --release --example summary_eval -- \
    --model tests/models/Qwen3.5-4B-Q4_K_M.gguf \
    [--sampling faithful|gemma4] [--context TOKENS] \
    [--noisy] [--pad MINUTES] [--terms "Name One, Name Two"] [--json] \
    tests/fixtures/meetings/*.json
  ```

  - `--json` prints one JSON object for each meeting, not Markdown. Each object has the load time, the time to the first text, the speed of writing, and counts of tokens. The model benchmark uses it (`npm run benchmark`, #8).
  - A known model runs with the context limit from the list of models, as in the app. `--context` sets a different limit. A small value makes the tool condense the meeting in parts, as for a long meeting. That is how to measure the "chunked" approach.
  - `--noisy` makes each transcript look like real output of speech recognition (see `noisier` in `eval/noise.rs`). It does not change the planted specifics. Set `SHOW_TRANSCRIPT=1` to print the transcript that each summary came from.
  - `--pad MINUTES` spreads the meeting across that many minutes of status updates about other things (see `padded` in `eval/noise.rs`). This tests if the specifics survive a long meeting.
  - For each meeting, the tool also reports the heading that each specific went under. It can require that groups of specifics share a heading (`together`, #162).
  - A fixture with no `title` has no title. The tool summarizes it under the default title of the app, and then names it with the title code of the app. It then checks the title against `title_words`.
  - The examples in the prompt are forbidden in every meeting that does not contain them. If one is in the notes, the model copied it.

  Code: the whole file
- The parts of this tool are in `examples/summary_eval/`, and each one names its file with `#[path]`. `chat_eval.rs` does the same. A plain `mod options;` here would look for `examples/options.rs`, and cargo builds each file in `examples/` as its own program.
  Code: `#[path = "summary_eval/options.rs"]`

### `src-tauri/examples/summary_eval/checks.rs`

- These are the examples that the summary prompts give, and the examples they gave before #162. If the notes for a meeting have one that the meeting does not, the model copied it from the prompt.
  Code: `const PROMPT_EXAMPLES: &[&str] = &[`
- This counts "Me" written as a word with a capital M. Notes have no reason to use it, because the notes must call the person who took them "you".
  Code: `pub fn me_as_name(notes: &str) -> usize`

### `src-tauri/examples/summary_eval/recorder.rs`

- This sends every call on to the model, and keeps each reply. So the tool can check the condensed parts as well as the final notes.
  Code: `pub struct Recorder<'a>`

### `src-tauri/examples/summary_eval/writing.rs`

- This picks the condensed parts that the final pass read, so `found_in_parts` counts only those (#459). The app reports `Progress::Reading` before each part, and the model gives one reply for each part. So the last round is the last `parts` replies of the first `parts_read` replies. Replies from earlier rounds come before it. The notes, and the reply about missing next steps, come after it. `SHOW_PARTS=1` prints this same text.
  Code: `let last_round = parts_read - parts..parts_read;`

### `src-tauri/examples/eval/fixture.rs`

- `summary_eval` and `chat_eval` both use this file, so the two tools read the same transcripts. It loads the model and prepares the transcript. The padding and the noise are in `eval/noise.rs`.
  Code: the whole file
- A fixture line is `[source, start in ms, text]`, or `[source, start in ms, text, speaker]` for a participant that Zoom or Slack names (#287). The transcript then shows the name in place of "Meeting Participants", as in the app. A line that the noise adds as an echo is a "Me" line, so it has no name.
  Code: `pub enum Segment {`
- Each transcript line keeps the index of the fixture line that it came from (`origin`). A line of padding or an aside has no origin. A line that the noise splits in two, or repeats as an echo, keeps the origin of its fixture line. So `chat_eval` can check a citation against the fixture, after padding and noise.
  Code: `pub origin: Option<usize>,`
- As in the app, a known model runs with the limit from the list of models. The tool finds the model by its file name, so it does not need to hash the model on every run.
  Code: `let limit = context.unwrap_or_else(|| {`

### `src-tauri/examples/eval/noise.rs`

- This is a small random number generator that always starts from the same seed. So the noisy transcripts are the same on every run.
  Code: `struct Lcg(u64);`
- This makes a clean transcript look like speech recognition output from a real call. It makes the first letter small, drops punctuation, and adds fillers. It splits sentences across segments, and adds small talk and echo. Echo is when the microphone picks up the words of the other people again, which happens without headphones. The planted facts do not change, so the checks still work.
  Code: `pub fn noisier(clean: &[Line]) -> Vec<Line>`

### `src-tauri/examples/eval/words.rs`

- An entry such as an `expect` entry matches only a whole word, in any case (#286). Before, it matched any part of a word, so "train" matched "Constraints". Three rules keep real matches:
  - A word can end in "s" or "es", so "hotspot" matches "hotspots".
  - A number can end in "st", "nd", "rd", or "th", so "21" matches "21st".
  - Digits joined by a comma or a point stay together, so "500" does not match "4,500".
  Code: `fn contains_word(text: &str, word: &str) -> bool {`

### `src-tauri/src/summarize/instructions.rs`

- These are your own summary instructions. They replace `prompt::DEFAULT_INSTRUCTIONS`. Earshot Notes stores only your text. So when you have none, summaries follow the default of the version of the app that runs them. Never write the text to the log.
  Code: the whole file

### `src-tauri/src/summarize/instructions/tests.rs`

- In a test: when Earshot Notes reads a stored value, it never compares it with the current default, and never changes it to the default. So an update that changes the default keeps your instructions.
  Code: `let store = Store::open_in_memory().unwrap();`

### `src-tauri/src/summarize/job.rs`

- These are the instructions for the notes. Earshot Notes reads them when you ask for the summary. So if you save new ones during the summary, this summary does not change.
  Code: `pub instructions: String,`
- This gives a name to a meeting that still has the default title. The name comes from the saved summary, and this returns the new title. It never makes the summary fail. If there is a problem, Earshot Notes writes it to the log, and the meeting keeps the default title.
  Code: `fn name_untitled(`
- Earshot Notes reads the title again, because you can rename the meeting while the summary runs.
  Code: `if store.get_meeting(meeting_id)?.meeting.title != DEFAULT_TITLE`
- Earshot Notes saves the new title only if the title is still the default. So a name that you give during the summary stays.
  Code: `Some(title) => Ok(store.name_untitled_meeting(meeting_id, &title)?),`

### `src-tauri/src/summarize/note_taker.rs`

- The transcript labels the lines of the person who takes the notes as "Me". Models copy that label as a name, for example "Me suggested a fix", or "(Me)" as the owner of a task. So this code writes "you" where the model wrote "Me" (#100). Earshot Notes tried to ask the model to write "you". Then the model gave tasks of other people to the person who took the notes. So Earshot Notes changes the word in the output instead. This works on text while it streams: it holds back only a word that could still become "Me".
  Code: the whole file

### `src-tauri/src/summarize/prompt.rs`

- These are the built-in instructions for a summary. You can replace them in **Settings** (see `summarize::instructions`). `READING_RULES` always comes after them.
  Code: `pub const DEFAULT_INSTRUCTIONS: &str = "You write meeting notes after a meeting ends, f...`
- These rules tell the model how to read the meeting data. They come after the instructions in use, your own or the default. So your own instructions cannot change how the model reads the input. The rules continue the last list of the default, without a heading of their own. With a separate "Reading the meeting" section, Qwen3.5 4B wrote only next steps for long, noisy meetings (#161).
  Code: `pub const READING_RULES: &str = "- The transcript comes from speech recognition and mis...`
- This puts lines into groups. The tokens of each group stay inside `budget`, from the token count of each line. A single line that is over the budget gets a group of its own.
  Code: `pub fn windows(lines: &[String], costs: &[usize], budget: usize) -> Vec<String>`

### `src-tauri/src/summarize/run.rs`

- The finished notes get a quarter of the context, and at most 4,096 tokens. The room for the output comes from the same context as the transcript. A larger share would make meetings need condensing sooner, and condensing loses detail.
  Code: `pub fn summary_tokens(context: usize) -> usize`
- The tokenizer can count text a little differently when it counts and when it writes. So Earshot Notes keeps 64 extra tokens free.
  Code: `const MARGIN_TOKENS: usize = 64;`
- Qwen3.5 4B often stops after the last topic. So when the instructions ask for a Next steps section, and the notes do not have it, this writes it. It uses the notes and what the notes came from. It gives nothing when nothing needs to be added.
  Code: `fn missing_next_steps(`
- The meeting is too long for one pass. So Earshot Notes condenses it in parts, until the parts fit together.
  Code: `let parts = condense(`
- Condensing never makes your notes shorter. So Earshot Notes first checks that the final prompt fits with no transcript at all. If it does not fit, the summary stops before the model runs.
  Code: `if !fits_summary(generator, &combined_prompt(request, &[]))?`
- Each round must join many pieces into fewer pieces, or the summary stops. When one piece is left, the model can condense it again, but only while its token count goes down. Without this check, the rounds could go on forever.
  Code: `if pieces.len() == 1 && !is_shorter(generator, &parts, &pieces)?`
- The error names your notes only when the same text fits without them. Otherwise, the error says that the context of the model is too small. With a small context, shorter notes can sometimes still help, because they leave more room to join parts.
  Code: `fn too_long_error(`

### `src-tauri/src/summarize/title.rs`

- This is the room for the reply. A title of 15 words needs about half of it.
  Code: `const MAX_TITLE_TOKENS: usize = 48;`
- This removes quotes around the title, emphasis, spaces, and punctuation at the end. Models put these inside each other (`"**Title**."`). So it does this again until none are left.
  Code: `fn trim_edges(mut text: &str) -> &str`

## Decisions

### Number of passes for a summary

#### Context

The app writes the notes with one call to the model. The call reads the transcript (`summary_messages`). When the meeting is too long, it reads condensed parts of the transcript instead (`combine_messages`).

Two times, notes left something out. Each time, a fix seemed to be a first pass: a call before the writer that prepares material for it.

- [#70](https://github.com/tapresle/Earshot-Notes/issues/70) tried **extract, then write.** The first pass lists the facts in the transcript. The writer gets that list and the transcript. `summary_eval` measured it with an `--approach extract` option. [#229](https://github.com/tapresle/Earshot-Notes/issues/229) removed that option after this decision.
- [#162](https://github.com/tapresle/Earshot-Notes/issues/162) tried **outline, then write.** The first pass plans the notes. The plan lists the topics in order, the points of the note-taker that the meeting did not discuss, the personal details, and the tasks. The writer gets that plan and the same input. It was the fallback that #162 named, after the prompt changes in [#164](https://github.com/tapresle/Earshot-Notes/pull/164).

#### Decision

Keep one pass. Do not add a pass before the notes that plans or extracts. Do not add one to get back specifics, sections, or the points of the note-taker. Fix those gaps in the prompt of the one pass, or use a larger model.

#### Evidence

##### Extract, then write (#70, 2026-10-08)

Measured on Gemma 4 E4B. Two meetings had 25 specifics in them on purpose ([results](https://github.com/tapresle/Earshot-Notes/issues/70#issuecomment-6050430141)):

- It took twice as long. On the long meeting it took 73 + 74 seconds. One pass took 40 + 32.
- On the long meeting it kept 20 specifics. One pass kept 24.
- It brought back values that speakers had corrected. The extraction lists both values, and the writer cannot tell which value is correct.

##### Outline, then write (#162, 2026-10-16)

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

#### Alternatives considered

- **Read the plan in code, and add its undiscussed points to the notes:** In condensed runs, the plan marks discussed topics as not discussed. So the code would add lines that are false.
- **More wordings of the plan:** Three wordings moved the counts by one or two, up or down. No wording fixed the hiring point or Porto. Each wording put personal notes into work meetings more often than one pass did.

#### Consequences

- One summary takes one call to the model. A condensed meeting takes one call for each part, plus one.
- The plan helped in one real way: `## Next steps` (from 13 to as many as 23 of 24 runs, and from 2 to 6 of 6 single passes). This probably comes from a clear list of tasks for the writer, not from the extra call. So it is worth a try as a change to the prompt of the one pass.
- `summary_eval` uses a fixed seed for sampling (`LlamaSampler::dist(1234)` in `src/llm/llama.rs`). So when you run it again, you get the same notes. To measure a change to a prompt, compare more configurations or fixtures. Do not run the same one again.

### Contents of a copied summary

A copy has the title, the date, and the whole summary.

### What happens to an edited summary

Your version stays until you replace it. A recording that stops never replaces it. When you select **Summarize**, the app asks first, because the model reads only the transcript and **My notes**, and your edits do not carry over. **Restore previous version** goes back one step, and a second restore undoes the first. The app also asks when your edits are in the version before the newest one, because another summary would put them out of reach.

An edit that you did not save stays when you open another meeting or **Settings**. If you quit the app, it is lost.

Options considered:

- **Give the model your edited summary.** This changes the prompt and needs evals. It can be a later story.
- **A list of all earlier versions.** One step back covers a mistake, and needs no new screen.
- **A warning before you leave the editor.** You can leave it in many ways, such as a search match or a stop from the menu bar. Each one would need the warning.

### When a summary is partial

A summary is partial when it was made during the recording, or when a transcript line ends after the part that it covers. The app works this out each time it reads a summary. The rule is the same for a summary that you edited and one that you did not. The tab, a copy, and the export agree. A summary made only from notes, before any recording, becomes partial when you record.

Options considered:

- **Store the change when a recording starts.** Then a recording with no speech would also make the summary partial, and each way to start a recording would need the update.
- **Only edited summaries.** Then a summary that you did not edit would still say that it covers the whole meeting after you record more.

### Whether marked moments change a summary

#### Context

While a meeting records, you can mark an important moment (#395). The plan was that the summary covers what the marked lines say. [Marked moments in summaries](../../benchmarks/20261224-marked-moments.md) has the measurements.

#### Decision

Marks do not change a summary. They show in the transcript and in exports only. The model gets the same prompt with and without marks.

#### Options

- **A label on each marked line in the transcript.** In one pass, it kept no more marked details and lost other details.
- **The marked lines again, in a block after the transcript.** In one pass, it kept a few more marked details, but it lost more of the other details. It made no clear difference if the lines had a label.
- **No change to the summary.** Marks cannot push anything out.

#### Why

A summary that loses details that nobody marked is worse than a summary that ignores marks. In condensed meetings, marks of 15 and 30 seconds showed no clear gain, so they do not justify the extra code.

### What happens when the notes are too long to summarize

The final prompt holds all of **My notes**. When they leave no room for the summary, Earshot Notes stops with an error. The error asks you to shorten the notes, or to choose a model with a larger context. Earshot Notes never shortens the notes itself (#456).

Options considered:

- **Condense the notes too.** This needs a new prompt and evals. It can also lose points that you chose to write.
- **Cut the notes at the limit.** The summary would leave out your last notes, and nothing would tell you.
- **A limit in the notes editor.** The limit depends on the model, and you can change the model later.

## Changes

- 2026-10-16: Added "Number of passes for a summary".
- 2026-12-16: Merged from `20261202-summaries-notes.md`, `20261016-one-pass-summaries.md`.
- 2026-12-23: Added "Contents of a copied summary".
- 2026-12-24: Added "What happens to an edited summary".
- 2026-12-24: Added "When a summary is partial".
- 2026-12-24: Added "Whether marked moments change a summary".
- 2026-12-28: Added "What happens when the notes are too long to summarize".
