# Qwen3.5 4B as the recommended local AI model

- **Status:** Accepted
- **Date:** 2026-10-11

## Context

[`20261003-embedded-llama-cpp.md`](20261003-embedded-llama-cpp.md) made Gemma 4 E2B the recommended model, because it was small and fast. But the benchmark of October 8 showed a problem. As meetings got longer, it lost more of the specifics. In one meeting of two hours, it kept none. [#96](https://github.com/tapresle/Earshot-Notes/issues/96) asked two questions: should it stay the recommended model, and should the list of models change?

The recommended model must:

- fit the budget of 10 GB on a Mac with 16 GB.
- keep the specifics in long meetings.
- start to write soon.
- answer questions in chat.
- have the Apache 2.0 or MIT license.

## Decision

Recommend Qwen3.5 4B (`Qwen3.5-4B-Q4_K_M.gguf`, 2.7 GB, Apache 2.0). Offer four models in all:

- **Qwen3.5 4B,** recommended.
- **Gemma 4 E4B,** from its QAT file (`gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf`), not from Q4_K_M.
- **Ministral 3 8B,** with no change.
- **Qwen3.5 9B,** new.

Remove Gemma 4 E2B, Phi-4 mini, Qwen3 4B Instruct, Qwen3 8B, and Ministral 3 14B.

## Evidence

From [`docs/benchmarks/20261011-summary-models.md`](../benchmarks/20261011-summary-models.md):

- Qwen3.5 4B kept 73 of 75 specifics. That ties for the most. Gemma 4 E2B kept 59.
- In a meeting of two hours, it used at most 3.8 GB of memory, the same as Gemma 4 E2B. Its cache grows 34 MB for each 1K tokens. The cache of Qwen3 4B Instruct grows 147 MB.
- For a meeting of two hours, it started to write the notes in 28 seconds on average. No other model started sooner.
- It writes as fast as the other small models, at 111 tokens per second.
- Qwen3.5 9B kept as many specifics, with no mistakes, in 6.6 GB.

## Alternatives considered

- **Keep Gemma 4 E2B, or move to its QAT file:** The QAT file uses less memory. But both keep only 59 or 60 specifics.
- **Ministral 3 8B as the recommended model:** It keeps as many specifics. But it needs 7.1 GB and a 16K context, and it takes twice as long to start to write.
- **Qwen3.5 9B as the recommended model:** It writes the most accurate notes. But it is a download of 5.7 GB, and it uses 6.6 GB of memory. It stays on the list for people who want it.
- **Granite 4.1:** The 3B model kept the fewest specifics in long meetings. The 8B model is over the budget.
- **Gemma 4 12B QAT:** Its cache grows 341 MB for each 1K tokens. So in a meeting of two hours it gets to 17.1 GB.

## Consequences

- Qwen3.5 is a thinking model: it can write its reasoning before its answer. The app makes its chat template with thinking turned off, as it did before for Qwen3. So the notes have no text of its reasoning.
- Every model on the list now runs at the context limit of 32K, except Ministral 3 8B. It stays at 16K.
- If you downloaded a model that the list removed, you keep it as an installed model. But it has no entry in the registry now. So it runs at the context limit of 32K for the whole app, not at its old limit. For Ministral 3 14B, that is more than the memory budget. To prevent this, remove it in **Settings**, and download a model from the list.
- The README and the website list the new models.
