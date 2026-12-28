# Finding and evaluating models

## Decisions

### How to find, evaluate, and add local AI models

#### Context

The app offers four local AI models for notes and chat. The list is in `KNOWN_MODELS` in `src-tauri/src/models/mod.rs`. Each entry pins a Hugging Face repository, a revision, and a SHA-256. The list changes only when someone edits that file. New open models come out every few weeks.

[#26](https://github.com/tapresle/Earshot-Notes/issues/26) asks six questions:

1. How does the project find new models?
2. Which models can the app offer?
3. How does the project evaluate a candidate the same way each time?
4. How does the list get to the app?
5. How do new models line up with llama.cpp upgrades?
6. What happens to a model that leaves the list?

Today, only part of question 3 has an answer. `summary_eval` and `npm run benchmark` measure the notes. Nothing measures chat. Chat uses the same model as the notes ([#24](https://github.com/tapresle/Earshot-Notes/issues/24)), so a model must be good at both.

This record covers only the models for notes and chat. Transcription models are in [#282](https://github.com/tapresle/Earshot-Notes/issues/282).

#### Decision

##### 1. Find new models with a weekly check

Add a model check to the weekly upstream workflow (`.github/workflows/upstream.yml`, `scripts/upstream/check.ts`). It runs in CI only. The app makes no network requests on its own.

The check reads the Hugging Face API for these sources:

- **Model vendors:** `Qwen`, `google`, `mistralai`, `ibm-granite`, `microsoft`, and `CohereLabs`.
- **GGUF publishers:** `ggml-org`, `unsloth`, and `AtomicChat`.

It also reads the llama.cpp release notes. A new architecture there can make a family usable.

The check keeps one open issue, "New model candidates", current. This issue is separate from "Upstream updates available". Pin updates and new models need different work. The issue lists each new repository that passes the filters in part 2. When nothing is new, the check closes the issue.

`scripts/upstream/reviewed.json` gets a `models` list. Each entry has the repository, the outcome, a reason, and a date. The outcome is one of these:

- **Benchmarked:** the write-up in `docs/benchmarks/` has the result.
- **Rejected:** the reason names the filter.
- **Waiting for the runtime:** the bundled llama.cpp can't load it yet.

A repository in the list doesn't come back in the issue.

You can also name a model yourself. It goes to the same filters.

##### 2. Filter the candidates before a download

The Hugging Face API gives the architecture, the parameter count, the context length, the chat template, and the file size of a GGUF repository. So most filters need no download. The check applies them in this order, from the cheapest to the most expensive:

1. **Size:** about 2B to 10B parameters. Smaller models lose specifics in long meetings. Larger models don't fit the budget.
2. **License:** Apache 2.0, MIT, or a license with no terms beyond those. The app is GPL 3.0.
3. **General purpose:** the model must answer questions as well as summarize. The check drops models that are fine-tuned for one task only, such as code or summaries.
4. **Original weights:** the check drops names with `Uncensored`, `LoRA`, `MLX`, `Coder`, or `Hermes`. A changed model is not the model that its vendor measured.
5. **Architecture:** the bundled llama.cpp must support it. If it doesn't, the outcome is "Waiting for the runtime".
6. **Memory estimate:** the file size, plus the key-value cache at the registry context limit. The layer and head counts are in the GGUF header. A range request for the first part of the file gets them. Models with linear attention, such as Qwen3.5, need less cache than the formula for full attention gives. If the estimate is near 10 GB, the benchmark decides.
7. **Chat template:** the template renders with minijinja, with thinking turned off. The template tests already do this for the listed models.

A GGUF publisher can have a file of a model that another publisher also has. The check uses the `base_model` tag to find the original model. It prefers the file from the vendor, then `ggml-org`, then `unsloth`. It uses a file from another publisher only when no other GGUF exists.

##### 3. Benchmark only a model that can change the list

A candidate that passes the filters gets benchmarked if it is one of these:

- **A successor** to a listed family, such as Qwen3.5 after Qwen3. Always benchmark these.
- **A smaller model** with the quality of a listed model.
- **A better quantization** of a listed model, such as a QAT file.
- **A new family** in the size range, with no listed model like it.

Benchmark one file for each model. Use the QAT or UD-Q4_K_XL file if one exists, otherwise Q4_K_M. Then the benchmark compares models, not quantizations.

##### 4. Evaluate notes and chat in one benchmark

###### Chat evaluation

Add `src-tauri/examples/chat_eval.rs`. It runs the app's own `chat::answer` with a real model. So it measures the retrieval, the history budget, and the citation filter that users get.

Each meeting fixture in `src-tauri/tests/fixtures/meetings/` gets a `questions` list. Each question has these fields:

- `ask`: the question.
- `expect` and `forbid`: the same format as for the notes.
- `cite`: the indexes of every fixture line that supports the answer.
- `cite_notes`: text from the notes passages that support the answer.
- `history`: optional. Earlier questions and answers, for a follow-up.

Each meeting has about eight questions, one of each type:

1. A fact, such as a ticket number.
2. A value that a speaker corrected. The answer must give the corrected value.
3. Who owns a task.
4. "What do I need to do?" The answer must treat "Me" as you.
5. A fact that only the notes have. The answer must cite an `N<n>` label.
6. A follow-up that needs the history, such as "And who is doing that?"
7. A question that the meeting can't answer. The answer must say so. It must not invent an answer.
8. A question that needs retrieval when the meeting is padded, because the meeting doesn't fit the context.

`chat_eval` scores each answer:

- The `expect` entries found and the `forbid` entries found.
- Citation precision: how many cited labels point to a line in `cite` or a passage in `cite_notes`.
- Answers with a right citation: how many answers cite at least one of them. `cite` lists every line that supports the answer, so a good answer can cite only one of them.
- For a question that the meeting can't answer: did the model refuse?
- The time to the first text, and the length of the answer.

Code can check citations, because each fixture knows which segment holds each fact. The notes have nothing like this.

###### One benchmark for both

`npm run benchmark` runs `chat_eval` after `summary_eval`, on the same inputs: every meeting, with `--noisy`, padded to 0, 60, and 120 minutes. Each run goes in its own process, so the peak memory stays correct. Both results go to one JSONL file. The `--report` table gets columns for chat.

Sampling is seeded. A second run of the same input gives the same output. So more inputs reduce noise, and repeat runs don't.

###### Better matching

`expect` and `forbid` match on word boundaries, not plain substrings. Today, "clud" matches "included". This changes current counts a little, so the same change runs the benchmark again for the listed models.

###### More meetings

Grow from three meetings to about six. Use invented names only. Add these:

- **Casual tasks:** tasks that people say casually, such as "I also need to send this email". In a test on 2026-10-13, no model wrote these as next steps.
- **Many speakers:** named speakers, as Zoom and Slack give.
- **A short meeting:** 5 minutes or less.

###### No model as a judge

The benchmark doesn't use a second model to grade the notes or the answers. A judge model is a second model to keep current. Its scores change when the judge changes. Code checks the counts, and a person reads the output.

##### 5. The bar for adding a model

A candidate joins the list only if it meets all of these:

- It stays within 10 GB of peak memory at every length.
- It keeps at least as many specifics as the recommended model, less 2 for each 75.
- It has no more `forbid` hits or invented tickets than the recommended model.
- It refuses at least as many chat questions that the meeting can't answer as the recommended model. A refusal is an answer with the app's sentence, "The meeting doesn't seem to cover that."
- None of its answers to those questions makes up an answer. A person reads every one of these answers, at every length.
- Its citation precision is at least that of the recommended model.
- A person reads its notes and answers for the short meeting and the 2-hour meeting of each fixture. The counts can't tell whether a decision reads as decided, or whether a section holds what it should.

The refusal rule compares with the recommended model, and it doesn't ask for every refusal. In the baseline, [`20261212-models.md`](../../benchmarks/20261212-models.md), Qwen3.5 4B used the app's sentence for 8 of 18 such questions. In the other 10 it said in other words that the meeting doesn't have the answer. The app doesn't look for the exact sentence, so the wording alone doesn't matter. An invented answer does matter, and only a person can tell an honest answer in other words from an invented one.

Each benchmark gets a write-up in `docs/benchmarks/`, as for [`20261011-summary-models.md`](../../benchmarks/20261011-summary-models.md). The write-up keeps a section for models that were considered and not run, with the reason.

##### 6. Ship the list with the app

Keep `KNOWN_MODELS` in the app. New models arrive with app releases. The app has no fetched model list.

- A release is small work. A new model can be the only change in a release.
- A fetched list needs a signing key, a place to publish the list, and a screen to fetch it. The app makes no network requests on its own, so you would also need to start each fetch.
- Each entry needs a matching `min_runtime`. A new llama.cpp needs a new app. So a fetched list can't add most new families.

Look at this again if good models wait a long time for a release.

##### 7. Upgrade llama.cpp with the model that needs it

A model that needs a newer llama.cpp waits in `reviewed.json` as "Waiting for the runtime". When one of these models is worth the upgrade, the same change does all of this:

1. Upgrade `llama-cpp-2`.
2. Set `RUNTIME_VERSION`, and the `min_runtime` of each model, to the new version.
3. Run the summary tests and the full benchmark again for every listed model, and for the candidates.
4. Add the new model.

This follows the update policy in `AGENTS.md`. A llama.cpp upgrade with no model or fix that needs it still waits.

##### 8. Keep retired models working

A model that leaves the list stays installed. You can use it until you remove it in **Settings**, if enough context fits in memory. It has no registry entry, so the app does not use its old limit. When the model loads, the app reads its file and calculates how much context fits in a memory budget of 10 GiB, 32K at most. If fewer than 4,096 tokens fit, the model does not load. The project doesn't keep a list of retired models and their limits ([Recommended local AI model](../architecture/local-ai-model.md#recommended-local-ai-model)).

#### Alternatives considered

- **Check by hand only:** this is what the project does today. It finds models late, and nothing records why a model was skipped.
- **One tracking issue for pins and models:** a pin update needs a benchmark of a known model. A candidate needs the filters and a decision. One issue would mix two kinds of work.
- **Benchmark every new GGUF:** `AtomicChat` alone published about 40 repositories from 2026-11-24 to 2026-12-12. Most were too large, changed, or not text models. Each benchmark needs a download of several GB, and a run for each meeting and each length.
- **A model as a judge:** see part 4.
- **A signed list that the app fetches:** see part 6. [#6](https://github.com/tapresle/Earshot-Notes/issues/6) tracks updates to the pins.

#### Consequences

- Each new model is a measured decision, with the same inputs and the same bar.
- Chat quality is measured for the first time. A model that writes good notes but invents chat answers can't join the list.
- The better matching changes the old counts. Compare new results only with results from the same matching.
- The weekly issue needs a person to read it. The filters only make the list shorter.
- Work to build, each with its own issue:
  1. `chat_eval` and the chat columns in `npm run benchmark`.
  2. Word-boundary matching, with a new baseline.
  3. The new meetings and their questions.
  4. The model check in the upstream workflow, with the `models` list in `reviewed.json`.

## Changes

- 2026-12-12: Added "How to find, evaluate, and add local AI models".
- 2026-12-16: Merged from `20261212-finding-and-evaluating-models.md`.
- 2026-12-19: Changed "How to find, evaluate, and add local AI models": a retired model gets a context limit measured from its file, not a fixed 32K (#377). For some models, 32K was more than the memory budget.
