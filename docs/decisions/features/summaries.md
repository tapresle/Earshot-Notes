# Summaries

## Notes

### `src-tauri/examples/summary_eval.rs`

- This tool summarizes synthetic meetings with a real model. Then it checks which planted specifics are still in the notes (#70). A test cannot judge how good a summary is. So use this tool to compare prompts, sampling settings, and approaches.

  ```bash
  cargo run --release --example summary_eval -- \
    --model tests/models/Qwen3.5-4B-Q4_K_M.gguf \
    [--sampling faithful|gemma4] [--context TOKENS] \
    [--noisy] [--pad MINUTES] [--terms "Name One, Name Two"] [--marks SECONDS] [--json] \
    tests/fixtures/meetings/*.json
  ```

  - `--json` prints one JSON object for each meeting, not Markdown. Each object has the load time, the time to the first text, the speed of writing, and counts of tokens. The model benchmark uses it (`npm run benchmark`, #8).
  - A known model runs with the context limit from the list of models, as in the app. `--context` sets a different limit. A small value makes the tool condense the meeting in parts, as for a long meeting. That is how to measure the "chunked" approach.
  - `--noisy` makes each transcript look like real output of speech recognition (see `noisier` in `eval/fixture.rs`). It does not change the planted specifics. Set `SHOW_TRANSCRIPT=1` to print the transcript that each summary came from.
  - `--pad MINUTES` spreads the meeting across that many minutes of status updates about other things (see `padded` in `eval/fixture.rs`). This tests if the specifics survive a long meeting.
  - For each meeting, the tool also reports the heading that each specific went under. It can require that groups of specifics share a heading (`together`, #162).
  - `--marks SECONDS` marks the moments in the `marks` list of each fixture (#395). `line` is the fixture line that someone says at the click. The mark covers that line and the given number of seconds before it. `expect` lists small details in the marked lines. A mark with an empty `expect` is on small talk. Often the 30 seconds before it have real content too. In `returning-topic`, line 33 has only small talk near it. The tool cannot check if the summary invents a topic from it, so read the notes. The tool counts how often the model wrote the label, before the app removes it. Without the option, there are no marks, but the tool still reports the details. So you can compare the two.
  - A fixture with no `title` has no title. The tool summarizes it under the default title of the app, and then names it with the title code of the app. It then checks the title against `title_words`.
  - The examples in the prompt are forbidden in every meeting that does not contain them. If one is in the notes, the model copied it.

  Code: the whole file
- These are the examples that the summary prompts give, and the examples they gave before #162. If the notes for a meeting have one that the meeting does not, the model copied it from the prompt.
  Code: `const PROMPT_EXAMPLES: &[&str] = &[`
- This sends every call on to the model, and keeps each reply. So the tool can check the condensed parts as well as the final notes.
  Code: `struct Recorder<'a>`
- This counts "Me" written as a word with a capital M. Notes have no reason to use it, because the notes must call the person who took them "you".
  Code: `fn me_as_name(notes: &str) -> usize`

### `src-tauri/examples/eval/fixture.rs`

- `summary_eval` and `chat_eval` both use this file, so the two tools read the same transcripts. It holds the padding, the noise, and the loading of the model.
  Code: the whole file
- A fixture line is `[source, start in ms, text]`, or `[source, start in ms, text, speaker]` for a participant that Zoom or Slack names (#287). The transcript then shows the name in place of "Meeting Participants", as in the app. A line that the noise adds as an echo is a "Me" line, so it has no name.
  Code: `pub enum Segment {`
- Each transcript line keeps the index of the fixture line that it came from (`origin`). A line of padding or an aside has no origin. A line that the noise splits in two, or repeats as an echo, keeps the origin of its fixture line. So `chat_eval` can check a citation against the fixture, after padding and noise.
  Code: `pub origin: Option<usize>,`
- As in the app, a known model runs with the limit from the list of models. The tool finds the model by its file name, so it does not need to hash the model on every run.
  Code: `let limit = context.unwrap_or_else(|| {`
- An entry such as an `expect` entry matches only a whole word, in any case (#286). Before, it matched any part of a word, so "train" matched "Constraints". Three rules keep real matches:
  - A word can end in "s" or "es", so "hotspot" matches "hotspots".
  - A number can end in "st", "nd", "rd", or "th", so "21" matches "21st".
  - Digits joined by a comma or a point stay together, so "500" does not match "4,500".
  Code: `fn contains_word(text: &str, word: &str) -> bool {`
- This is a small random number generator that always starts from the same seed. So the noisy transcripts are the same on every run.
  Code: `struct Lcg(u64);`
- This makes a clean transcript look like speech recognition output from a real call. It makes the first letter small, drops punctuation, and adds fillers. It splits sentences across segments, and adds small talk and echo. Echo is when the microphone picks up the words of the other people again, which happens without headphones. The planted facts do not change, so the checks still work.
  Code: `fn noisier(clean: &[Line]) -> Vec<Line>`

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

### `src-tauri/src/summarize/label.rs`

- The rule tells the model not to write `[IMPORTANT]` in the notes. A model can still copy it, so this code removes the label, and the colon or space after it. It also removes the label in bold and in small letters. This works on text while it streams: it holds back only text that could still become the label. It runs only when the meeting has marked lines. So a meeting about that text keeps it.
  Code: `impl LabelRemover {`

### `src-tauri/src/summarize/marked.rs`

- This rule goes to the model only when the meeting has marked lines. So the prompt of every other meeting does not change. It comes after `READING_RULES`, so it also works with your own instructions.
  Code: `pub const MARKED_RULE: &str`
- This puts the marked lines in order, nearest to a click first. When the lines do not all fit, the ones furthest from a click are left out.
  Code: `pub fn closest_to_clicks(`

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
  Code: `let overhead = generator.prompt_tokens(&part_messages(`
- The label and the rule need some room too. When only they do not fit in one pass, the meeting goes to the model without them. Otherwise a mark would make the app condense the meeting, and lose details that nobody marked.
  Code: `if fits(generator, &labeled, summary_room, context)? {`
- To condense a transcript loses details. So the final pass of a long meeting also gets the marked lines, word for word. The parts themselves do not change. The marked lines use only the space that is left, and at most a quarter of the context. So a mark never makes a summary fail, and marks cannot push out the rest of the meeting.
  Code: `fn add_marked_lines(`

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

## Changes

- 2026-10-16: Added "Number of passes for a summary".
- 2026-12-16: Merged from `20261202-summaries-notes.md`, `20261016-one-pass-summaries.md`.
- 2026-12-23: Added "Contents of a copied summary".
- 2026-12-24: Added "What happens to an edited summary".
- 2026-12-24: Added "When a summary is partial".
