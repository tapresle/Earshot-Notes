// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { BUDGET_BYTES } from "../benchmark/run";
import { checkGeneralPurpose, checkLicense, checkOriginalWeights, checkSize, firstFilters, pickFile, type TreeEntry } from "./filters";
import { kvCacheBytes, readAttentionShape, TruncatedHeader } from "./gguf";
import { LIST_LIMIT, type Listing, listSource, listUrl } from "./listings";
import type { ModelCheck } from "./modelCheck";
import { REJECTED_SHOWN, renderModelReport } from "./modelReport";
import { checkModels, type Inputs } from "./models";
import type { FetchJson } from "./network";
import { MODEL_OUTCOMES, NOTHING_REVIEWED, type Reviewed } from "./reviewed";
import { readMaxContext, readRuntime, type Runtime } from "./runtime";

const repoFile = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

type Value = { type: "u32"; value: number } | { type: "string"; value: string } | { type: "u32s"; value: number[] } | { type: "strings"; value: string[] };

function gguf(entries: [string, Value][]): Uint8Array {
  const parts: number[] = [];
  const u32 = (n: number) => parts.push(n & 0xff, (n >> 8) & 0xff, (n >> 16) & 0xff, (n >>> 24) & 0xff);
  const u64 = (n: number) => {
    u32(n);
    u32(0);
  };
  const text = (s: string) => {
    const bytes = new TextEncoder().encode(s);
    u64(bytes.length);
    parts.push(...bytes);
  };
  parts.push(..."GGUF".split("").map((c) => c.charCodeAt(0)));
  u32(3);
  u64(426);
  u64(entries.length);
  for (const [key, entry] of entries) {
    text(key);
    if (entry.type === "u32") {
      u32(4);
      u32(entry.value);
    } else if (entry.type === "string") {
      u32(8);
      text(entry.value);
    } else if (entry.type === "u32s") {
      u32(9);
      u32(4);
      u64(entry.value.length);
      entry.value.forEach(u32);
    } else {
      u32(9);
      u32(8);
      u64(entry.value.length);
      entry.value.forEach(text);
    }
  }
  return new Uint8Array(parts);
}

const u32 = (value: number): Value => ({ type: "u32", value });
const str = (value: string): Value => ({ type: "string", value });

const QWEN35_HEADER: [string, Value][] = [
  ["general.architecture", str("qwen35")],
  ["general.name", str("Qwen3.5-4B")],
  ["general.tags", { type: "strings", value: ["unsloth", "image-text-to-text"] }],
  ["qwen35.block_count", u32(32)],
  ["qwen35.context_length", u32(262144)],
  ["qwen35.embedding_length", u32(2560)],
  ["qwen35.attention.head_count", u32(16)],
  ["qwen35.attention.head_count_kv", u32(4)],
  ["qwen35.attention.key_length", u32(256)],
  ["qwen35.attention.value_length", u32(256)],
  ["qwen35.full_attention_interval", u32(4)],
  ["tokenizer.ggml.model", str("gpt2")],
  ["tokenizer.ggml.tokens", { type: "strings", value: Array.from({ length: 2000 }, (_, i) => `token${i}`) }],
];
const QWEN35_CACHE = 32 * 4 * (256 + 256) * 2 * 32_768;

describe("reading the GGUF header", () => {
  it("reads the attention shape and stops before the vocabulary", () => {
    const bytes = gguf(QWEN35_HEADER);
    const tokenizerStart = bytes.length - 2000 * 20;

    expect(readAttentionShape(bytes.subarray(0, tokenizerStart))).toEqual({
      architecture: "qwen35",
      blockCount: 32,
      headCount: 16,
      headCountKv: 4,
      embeddingLength: 2560,
      keyLength: 256,
      valueLength: 256,
    });
  });

  it("asks for more bytes when the header is cut short", () => {
    expect(() => readAttentionShape(gguf(QWEN35_HEADER).subarray(0, 200))).toThrow(TruncatedHeader);
  });

  it("estimates the cache for full attention at the context limit", () => {
    expect(kvCacheBytes(readAttentionShape(gguf(QWEN35_HEADER)), 32_768)).toBe(QWEN35_CACHE);
  });

  it("uses the head length from the embedding, and per-layer key-value heads", () => {
    const shape = readAttentionShape(
      gguf([
        ["general.architecture", str("toy")],
        ["toy.block_count", u32(3)],
        ["toy.embedding_length", u32(1024)],
        ["toy.attention.head_count", u32(8)],
        ["toy.attention.head_count_kv", { type: "u32s", value: [2, 0, 6] }],
      ]),
    );

    expect(kvCacheBytes(shape, 10)).toBe((2 + 0 + 6) * (128 + 128) * 2 * 10);
  });
});

const listing = (id: string, overrides: Partial<Listing> = {}): Listing => ({
  id,
  createdAt: "2026-12-05T10:00:00.000Z",
  pipeline_tag: "text-generation",
  tags: [],
  cardData: { license: "apache-2.0" },
  gguf: { total: 4_205_751_296, architecture: "qwen35", chat_template: "{{ messages }}" },
  ...overrides,
});
const quantizedFrom = (base: string) => [`base_model:${base}`, `base_model:quantized:${base}`];

const QWEN_NEXT = "Qwen/Qwen3.6-4B";
const VENDOR_GGUF = listing("Qwen/Qwen3.6-4B-GGUF");
const GGML_GGUF = listing("ggml-org/Qwen3.6-4B-GGUF", { tags: quantizedFrom(QWEN_NEXT) });
const UNSLOTH_GGUF = listing("unsloth/Qwen3.6-4B-GGUF", { tags: quantizedFrom(QWEN_NEXT) });

describe("the filters", () => {
  it("keeps about 2B to 10B parameters", () => {
    expect(checkSize(listing("a/b")).passed).toBe(true);
    expect(checkSize(listing("a/b", { gguf: { total: 1_700_000_000 } }))).toMatchObject({ passed: false, detail: "1.7B parameters" });
    expect(checkSize(listing("a/b", { gguf: { total: 25_200_000_000 } })).passed).toBe(false);
    expect(checkSize(listing("a/b", { gguf: {} }))).toMatchObject({ passed: false, detail: "no parameter count" });
  });

  it("keeps Apache 2.0 and MIT, from the model card or the tags", () => {
    expect(checkLicense(listing("a/b")).passed).toBe(true);
    expect(checkLicense(listing("a/b", { cardData: {}, tags: ["license:mit"] })).passed).toBe(true);
    expect(checkLicense(listing("a/b", { cardData: { license: "other" } }))).toMatchObject({ passed: false, detail: "other" });
    expect(checkLicense(listing("a/b", { cardData: {} })).passed).toBe(false);
  });

  it("drops models that don't chat, or that are tuned for one task", () => {
    expect(checkGeneralPurpose(listing("a/b", { pipeline_tag: "image-text-to-text" })).passed).toBe(true);
    expect(checkGeneralPurpose(listing("a/b", { pipeline_tag: "automatic-speech-recognition" }))).toMatchObject({
      passed: false,
      detail: "pipeline automatic-speech-recognition",
    });
    expect(checkGeneralPurpose(listing("a/CCORE-Web-Coder-4B-GGUF"))).toMatchObject({ passed: false, detail: '"coder" in the name' });
    expect(checkGeneralPurpose(listing("a/Inkling-2-Mini-Base-GGUF")).passed).toBe(false);
  });

  it("drops changed weights, by name or by how the repository relates to its base model", () => {
    expect(checkOriginalWeights(GGML_GGUF)).toMatchObject({ passed: true, detail: QWEN_NEXT });
    expect(checkOriginalWeights(listing("a/Qwen3.6-4B-Uncensored-GGUF", { tags: quantizedFrom(QWEN_NEXT) }))).toMatchObject({
      passed: false,
      detail: '"uncensored" in the name',
    });
    for (const word of ["LoRA", "MLX", "Hermes"]) {
      expect(checkOriginalWeights(listing(`a/Qwen3.6-4B-${word}-GGUF`)).passed).toBe(false);
    }
    const finetune = listing("a/Smart-4B-GGUF", { tags: [`base_model:${QWEN_NEXT}`, `base_model:finetune:${QWEN_NEXT}`] });
    expect(checkOriginalWeights(finetune)).toMatchObject({ passed: false, detail: `a finetune of ${QWEN_NEXT}` });
    const other = listing("AtomicChat/Lumine2-GGUF", { tags: quantizedFrom("LumineResearch/Lumine2") });
    expect(checkOriginalWeights(other).detail).toBe("LumineResearch/Lumine2 isn't from a listed vendor");
  });

  it("takes a vendor's own GGUF repository as the original model", () => {
    expect(checkOriginalWeights(VENDOR_GGUF)).toMatchObject({ passed: true, detail: QWEN_NEXT });
  });

  it("applies the filters in order and stops at the first that fails", () => {
    const results = firstFilters(listing("a/Big-Coder", { gguf: { total: 30e9 }, cardData: { license: "other" } }));

    expect(results.map((r) => [r.filter, r.passed])).toEqual([["size", false]]);
  });
});

describe("picking the file to benchmark", () => {
  const entry = (path: string, size = 1): TreeEntry => ({ type: "file", path, size });

  it("prefers UD-Q4_K_XL, then Q4_K_M", () => {
    const tree = [entry("M-Q8_0.gguf"), entry("M-Q4_K_M.gguf"), entry("M-UD-Q4_K_XL.gguf")];

    expect(pickFile("unsloth/M-GGUF", tree)?.path).toBe("M-UD-Q4_K_XL.gguf");
    expect(pickFile("ggml-org/M-GGUF", tree.slice(0, 2))?.path).toBe("M-Q4_K_M.gguf");
  });

  it("takes the Q4_0 file of a QAT repository, and skips projectors and split files", () => {
    const tree = [entry("mmproj-M-Q4_K_M.gguf"), entry("M-Q4_K_M-00001-of-00002.gguf"), entry("M-qat-Q4_0.gguf")];

    expect(pickFile("google/M-it-qat-GGUF", tree)?.path).toBe("M-qat-Q4_0.gguf");
    expect(pickFile("google/M-it-GGUF", tree)).toBeUndefined();
  });
});

const RUNTIME: Runtime = { version: "0.1.161", commit: "d81235049384534c167caea52b85a694f6103d14", architectures: new Set(["qwen35", "gemma4"]) };
const SINCE = "2026-11-01";
const tree = (repo: string, size = 2_800_000_000): TreeEntry[] => [
  { type: "file", path: `${repo.split("/")[1].replace(/-GGUF$/, "")}-Q4_K_M.gguf`, size },
];
const treeUrl = (repo: string) => `https://huggingface.co/api/models/${repo}/tree/main`;
const fileUrl = (repo: string) => `https://huggingface.co/${repo}/resolve/main/${tree(repo)[0].path}`;

function network(lists: Record<string, Listing[]>, extra: Record<string, unknown> = {}, headers: Record<string, Uint8Array> = {}) {
  const requests: string[] = [];
  const responses: Record<string, unknown> = { ...extra };
  for (const [author, listings] of Object.entries(lists)) responses[listUrl(author)] = listings;
  const fetchJson: FetchJson = async (url) => {
    requests.push(url);
    if (!(url in responses)) throw new Error(`unexpected request to ${url}`);
    return responses[url];
  };
  const fetchBytes = async (url: string, length: number) => {
    requests.push(url);
    const bytes = headers[url] ?? gguf(QWEN35_HEADER);
    return bytes.subarray(0, length);
  };
  return { net: { fetchJson, fetchBytes }, requests };
}

const inputs = (overrides: Partial<Inputs> = {}): Inputs => ({
  runtime: RUNTIME,
  context: 32_768,
  listed: [],
  reviewed: NOTHING_REVIEWED,
  since: SINCE,
  ...overrides,
});

const names = (check: ModelCheck) => ({
  candidates: check.candidates.map((a) => a.repo),
  waiting: check.waiting.map((a) => a.repo),
  rejected: check.rejected.map((a) => a.repo),
});

describe("checking for new models", () => {
  it("prefers the vendor's file, then ggml-org, then unsloth, and names the others", async () => {
    const { net } = network(
      { Qwen: [VENDOR_GGUF], "ggml-org": [GGML_GGUF], unsloth: [UNSLOTH_GGUF] },
      { [treeUrl(VENDOR_GGUF.id)]: tree(VENDOR_GGUF.id) },
    );

    const check = await checkModels(["unsloth", "ggml-org", "Qwen"], inputs(), net);

    expect(names(check).candidates).toEqual([VENDOR_GGUF.id]);
    expect(check.candidates[0].sameModel).toEqual([GGML_GGUF.id, UNSLOTH_GGUF.id]);
  });

  it("takes the next publisher when the preferred one has no file to benchmark", async () => {
    const { net } = network(
      { "ggml-org": [GGML_GGUF], unsloth: [UNSLOTH_GGUF] },
      { [treeUrl(GGML_GGUF.id)]: [{ type: "file", path: "Qwen3.6-4B-Q8_0.gguf", size: 4e9 }], [treeUrl(UNSLOTH_GGUF.id)]: tree(UNSLOTH_GGUF.id) },
    );

    const check = await checkModels(["unsloth", "ggml-org"], inputs(), net);

    expect(check.candidates.map((a) => [a.repo, a.file])).toEqual([[UNSLOTH_GGUF.id, "Qwen3.6-4B-Q4_K_M.gguf"]]);
  });

  it("estimates memory from the file size and the header, with a range request", async () => {
    const { net, requests } = network({ "ggml-org": [GGML_GGUF] }, { [treeUrl(GGML_GGUF.id)]: tree(GGML_GGUF.id) });

    const [candidate] = (await checkModels(["ggml-org"], inputs(), net)).candidates;

    expect(requests).toContain(fileUrl(GGML_GGUF.id));
    expect(candidate.results.find((r) => r.filter === "memory")).toEqual({
      filter: "memory",
      passed: true,
      detail: "6.6 GB: 2.6 GB file and 4.0 GB cache at 32,768 tokens",
    });
  });

  it("leaves a model near the budget to the benchmark, and rejects one well over it", async () => {
    const near = BUDGET_BYTES + 1e9 - QWEN35_CACHE;
    const over = BUDGET_BYTES * 1.3 - QWEN35_CACHE;
    for (const [size, passed] of [
      [near, true],
      [over, false],
    ] as const) {
      const { net } = network({ "ggml-org": [GGML_GGUF] }, { [treeUrl(GGML_GGUF.id)]: tree(GGML_GGUF.id, size) });

      const check = await checkModels(["ggml-org"], inputs(), net);

      const assessed = [...check.candidates, ...check.rejected][0];
      const memory = assessed.results.find((r) => r.filter === "memory");
      expect(memory?.passed).toBe(passed);
      expect(memory?.detail.includes("the benchmark decides")).toBe(passed);
    }
  });

  it("reads more of the header when the first read is too short", async () => {
    const header = gguf([["general.padding", str("x".repeat(70_000))], ...QWEN35_HEADER]);
    const { net, requests } = network({ "ggml-org": [GGML_GGUF] }, { [treeUrl(GGML_GGUF.id)]: tree(GGML_GGUF.id) }, { [fileUrl(GGML_GGUF.id)]: header });

    const check = await checkModels(["ggml-org"], inputs(), net);

    expect(requests.filter((r) => r === fileUrl(GGML_GGUF.id))).toHaveLength(2);
    expect(check.candidates[0].results.find((r) => r.filter === "memory")?.detail).toMatch(/^6\.6 GB/);
  });

  it("puts an architecture the bundled llama.cpp lacks under waiting, without a download", async () => {
    const aion = listing("AtomicChat/Aion-1.0-Instruct-2.3B-GGUF", {
      cardData: { license: "mit" },
      gguf: { total: 2_300_000_000, architecture: "aion", chat_template: "x" },
      tags: quantizedFrom("microsoft/Aion-1.0-Instruct-2.3B"),
    });
    const { net, requests } = network({ AtomicChat: [aion] });

    const check = await checkModels(["AtomicChat"], inputs(), net);

    expect(names(check).waiting).toEqual([aion.id]);
    expect(check.waiting[0].results.at(-1)?.detail).toBe("aion, not in llama-cpp-2 0.1.161");
    expect(requests).toEqual([listUrl("AtomicChat")]);
  });

  it("rejects a model with no chat template", async () => {
    const noTemplate = { ...GGML_GGUF, gguf: { total: 4.2e9, architecture: "qwen35" } };
    const { net } = network({ "ggml-org": [noTemplate] }, { [treeUrl(GGML_GGUF.id)]: tree(GGML_GGUF.id) });

    const check = await checkModels(["ggml-org"], inputs(), net);

    expect(check.rejected[0].results.at(-1)).toMatchObject({ filter: "chat template", passed: false });
  });

  it("marks the chat template as not checked, because rendering it needs minijinja", async () => {
    const { net } = network({ "ggml-org": [GGML_GGUF] }, { [treeUrl(GGML_GGUF.id)]: tree(GGML_GGUF.id) });

    const [candidate] = (await checkModels(["ggml-org"], inputs(), net)).candidates;

    expect(candidate.results.at(-1)?.detail).toMatch(/^not checked/);
  });

  it("skips a reviewed repository, a listed one, and other files of a listed model", async () => {
    const reviewed: Reviewed = {
      ...NOTHING_REVIEWED,
      models: [{ repo: GGML_GGUF.id, outcome: "rejected", reason: "original weights: a test", date: "2026-12-12" }],
    };
    const listedRepo = "unsloth/Qwen3.5-4B-GGUF";
    const sameAsListed = listing("ggml-org/Qwen3.5-4B-GGUF", { tags: quantizedFrom("Qwen/Qwen3.5-4B") });
    const { net, requests } = network(
      { "ggml-org": [GGML_GGUF, sameAsListed], unsloth: [listing(listedRepo, { tags: quantizedFrom("Qwen/Qwen3.5-4B") })] },
      { [`https://huggingface.co/api/models/${listedRepo}?expand[]=tags`]: { id: listedRepo, tags: quantizedFrom("Qwen/Qwen3.5-4B") } },
    );

    const check = await checkModels(["ggml-org", "unsloth"], inputs({ reviewed, listed: [listedRepo] }), net);

    expect(names(check)).toEqual({ candidates: [], waiting: [], rejected: [] });
    expect(requests.some((r) => r.includes("/tree/"))).toBe(false);
  });

  it("brings back nothing that the committed reviewed list holds", async () => {
    const committed = JSON.parse(repoFile("scripts/upstream/reviewed.json")) as Reviewed;

    expect(Array.isArray(committed.models)).toBe(true);
    for (const entry of committed.models) {
      expect(MODEL_OUTCOMES).toContain(entry.outcome);
      expect(entry.reason.length).toBeGreaterThan(0);
      expect(entry.date).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    }
  });
});

describe("listing a source", () => {
  it("keeps only repositories created since the start date", async () => {
    const old = listing("ggml-org/Old-GGUF", { createdAt: "2026-10-31T23:59:59.000Z" });
    const { net } = network({ "ggml-org": [GGML_GGUF, old] });

    expect((await listSource("ggml-org", SINCE, net.fetchJson)).map((l) => l.id)).toEqual([GGML_GGUF.id]);
  });

  it("fails loudly when one page can't hold every new repository", async () => {
    const full = Array.from({ length: LIST_LIMIT }, (_, i) => listing(`AtomicChat/M${i}-GGUF`));
    const { net } = network({ AtomicChat: full });

    await expect(listSource("AtomicChat", SINCE, net.fetchJson)).rejects.toThrow(/raise LIST_LIMIT or move MODELS_SINCE/);
  });
});

describe("the runtime", () => {
  it("reads the architectures from the llama.cpp commit that the locked crate bundles", async () => {
    const source = '{ LLM_ARCH_QWEN35, "qwen35" },\n    { LLM_ARCH_GEMMA4,   "gemma4"   },\n';
    const { net } = network(
      {},
      {
        "https://api.github.com/repos/utilityai/llama-cpp-rs/contents/llama-cpp-sys-2/llama.cpp?ref=0.1.161": {
          type: "submodule",
          sha: RUNTIME.commit,
        },
        [`https://api.github.com/repos/ggml-org/llama.cpp/contents/src/llama-arch.cpp?ref=${RUNTIME.commit}`]: {
          type: "file",
          sha: "f".repeat(40),
          encoding: "base64",
          content: Buffer.from(source).toString("base64"),
        },
      },
    );

    expect(await readRuntime("0.1.161", net.fetchJson)).toEqual(RUNTIME);
  });

  it("reads the default context limit from the app", () => {
    expect(readMaxContext(repoFile("src-tauri/src/llm/llama.rs"))).toBe(32_768);
  });
});

describe("the model report", () => {
  const assessed = (repo: string, createdAt = "2026-12-05T10:00:00.000Z") => ({
    repo,
    createdAt,
    base: QWEN_NEXT,
    results: [{ filter: "size" as const, passed: false, detail: "25.2B parameters" }],
    sameModel: [],
  });

  it("is empty when every new repository was rejected, so the issue closes", () => {
    expect(renderModelReport({ candidates: [], waiting: [], rejected: [assessed("a/b")] }, RUNTIME)).toBe("");
  });

  it("lists each candidate with its filter results, and the waiting and rejected ones", async () => {
    const aion = listing("AtomicChat/Aion-GGUF", { gguf: { total: 2.3e9, architecture: "aion" }, tags: quantizedFrom("microsoft/Aion") });
    const big = listing("unsloth/Qwen4-35B-A3B-GGUF", { gguf: { total: 56.4e9 }, tags: quantizedFrom("Qwen/Qwen4-35B-A3B") });
    const { net } = network({ Qwen: [VENDOR_GGUF], "ggml-org": [GGML_GGUF], AtomicChat: [aion], unsloth: [big] }, { [treeUrl(VENDOR_GGUF.id)]: tree(VENDOR_GGUF.id) });

    const report = renderModelReport(await checkModels(["Qwen", "ggml-org", "AtomicChat", "unsloth"], inputs(), net), RUNTIME);

    expect(report).toContain(
      "| [`Qwen/Qwen3.6-4B-GGUF`](https://huggingface.co/Qwen/Qwen3.6-4B-GGUF) | `Qwen3.6-4B-Q4_K_M.gguf` | 4.2B parameters | apache-2.0 | qwen35 | 6.6 GB: 2.6 GB file and 4.0 GB cache at 32,768 tokens | not checked: rendering needs minijinja, so the benchmark checks it | `ggml-org/Qwen3.6-4B-GGUF` |",
    );
    expect(report).toContain("## Waiting for the runtime");
    expect(report).toContain("| [`AtomicChat/Aion-GGUF`](https://huggingface.co/AtomicChat/Aion-GGUF) | aion, not in llama-cpp-2 0.1.161 |");
    expect(report).toContain("| [`unsloth/Qwen4-35B-A3B-GGUF`](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF) | 2026-12-05 | size | 56.4B parameters |");
  });

  it("shows only the newest rejected repositories, so the issue stays under GitHub's size limit", () => {
    const rejected = Array.from({ length: REJECTED_SHOWN + 5 }, (_, i) => assessed(`a/m${i}`, `2026-11-${String((i % 28) + 1).padStart(2, "0")}T00:00:00.000Z`));
    const waiting = [{ ...assessed("a/waiting"), results: [] }];

    const report = renderModelReport({ candidates: [], waiting, rejected }, RUNTIME);

    expect(report.match(/^\| \[`a\/m\d+`\]/gm)).toHaveLength(REJECTED_SHOWN);
    expect(report).toContain("The 5 older ones aren't shown.");
    expect(report).not.toContain("2026-11-01 |");
  });
});
