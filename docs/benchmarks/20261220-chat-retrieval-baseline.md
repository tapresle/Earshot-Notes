# Chat retrieval baseline after #296

Measured December 20, 2026, for [#376](https://github.com/tapresle/Earshot-Notes/issues/376), on commit `b8a5923a6cbf69250eed441b555c13947342fff3`. The run used Qwen3.5 4B Q4_K_M (unsloth revision `720bb03`), llama-cpp-2 0.1.161, and Metal on an Apple M5 Max with 128 GB of memory and macOS 27.2.1. The local model file matched the registry checksum.

**Result:** This is the current baseline for retrieval changes on the recommended model. Compared with the [December 12 benchmark](20261212-models.md), 148 of 150 answers are byte-identical. The two changed answers are both about notes in two-hour meetings. This run does not change the model recommendation or the retrieval code.

## Method

- Run `chat_eval` on the same six synthetic meetings as the December 12 benchmark, with `--noisy` at the original fixture length and padded to 60 and 120 minutes. The model has a 32,768-token context. Each length has 50 questions: 44 answerable and six unanswerable.
- Run one process per length, rather than one per fixture and length as in the December 12 benchmark. Use answer scores, not timings, for the comparison. The new run batches fixtures in a process and does not measure peak memory.
- Match records to the prior benchmark by padding length, fixture, and question. Verify that each question appears once per length and that each record has the expected model, context, and noise setting.

From `src-tauri/`:

```sh
cargo build --offline --locked --release --example chat_eval
for minutes in 0 60 120; do
  target/release/examples/chat_eval \
    --model tests/models/Qwen3.5-4B-Q4_K_M.gguf \
    --context 32768 --noisy --pad "$minutes" --json \
    tests/fixtures/meetings/*.json
done
```

The [raw results](20261220-chat-retrieval-baseline.jsonl) contain one record per question, including each answer and its scores.

## Results

| Length | Facts found | Forbidden matches | Right citations | Answerable questions with a right citation | Correct refusals | False refusals | Questions that received fewer than all sources |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 54 of 55 | 2 | 66 of 83 | 44 of 44 | 1 of 6 | 0 of 44 | 0 of 50 |
| 60 minutes | 54 of 55 | 2 | 61 of 82 | 42 of 44 | 3 of 6 | 0 of 44 | 9 of 50 |
| 120 minutes | 47 of 55 | 0 | 55 of 67 | 37 of 44 | 4 of 6 | 1 of 44 | 50 of 50 |
| **Total** | **155 of 165** | **4** | **182 of 232** | **123 of 132** | **8 of 18** | **1 of 132** | **59 of 150** |

A refusal counts only when the answer contains the app's refusal sentence. An answer that says the information is missing in other words does not count. A right citation points to a fixture line or notes passage marked as supporting the answer.

- **Office move:** At 120 minutes, “What topics did I list in my notes?” improves from zero of three facts to three of three. The answer writes `[Cite: N1, N2, N3]`, which is not a recognized citation group, so it still has no usable citations. The shorter wording, “What topics did I list?”, is not in this baseline.
- **Casual tasks:** At 120 minutes, “What did I want to cover, according to my notes?” still misses the beta date, but it now cites two correct notes passages instead of one incorrect transcript line. The beta date is also missing at the original length, where the model receives every source. Retrieval alone does not explain this miss.
- **Remaining false refusal:** At 120 minutes, “What is he asking them?” receives no sources and returns the app's refusal sentence. The same question finds its expected fact at both shorter lengths. This provides a case for testing how retrieval uses the question's history.
