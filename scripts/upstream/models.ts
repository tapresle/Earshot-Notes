import { readFile } from "node:fs/promises";
import { BUDGET_BYTES } from "../benchmark/run.ts";
import { type FetchJson, readCratePin, readModelPins, type Reviewed } from "./check.ts";
import { kvCacheBytes, readAttentionShape, TruncatedHeader } from "./gguf.ts";

export const VENDORS = ["Qwen", "google", "mistralai", "ibm-granite", "microsoft", "CohereLabs"];
export const GGUF_PUBLISHERS = ["ggml-org", "unsloth", "AtomicChat"];
export const MODELS_SINCE = "2026-11-01";
export const LIST_LIMIT = 1000;
export const REJECTED_SHOWN = 100;
export const MIN_PARAMETERS = 1.9e9;
export const MAX_PARAMETERS = 10.5e9;
export const LICENSES = ["apache-2.0", "mit"];
export const NEAR_BUDGET_BYTES = BUDGET_BYTES * 1.2;
export const HEADER_READS = [64 * 1024, 1024 * 1024, 8 * 1024 * 1024];

const CHAT_PIPELINES = ["text-generation", "image-text-to-text"];
const SINGLE_TASK_WORDS = ["coder", "code", "math", "embedding", "reranker", "guard", "summarizer", "summarization", "ocr", "translate", "translation", "base"];
const CHANGED_WEIGHT_WORDS = ["uncensored", "lora", "mlx", "coder", "hermes"];
const BASE_RELATION = /^base_model:(?:(adapter|finetune|merge|quantized):)?(.+)$/;

export type FetchBytes = (url: string, length: number) => Promise<Uint8Array>;

export interface Listing {
  id: string;
  createdAt: string;
  pipeline_tag?: string;
  tags?: string[];
  cardData?: { license?: string };
  gguf?: { total?: number; architecture?: string; chat_template?: string };
}

export type Filter = "size" | "license" | "general purpose" | "original weights" | "architecture" | "memory" | "chat template";

export interface FilterResult {
  filter: Filter;
  passed: boolean;
  detail: string;
}

export interface Assessment {
  repo: string;
  createdAt: string;
  base: string;
  results: FilterResult[];
  file?: string;
  sameModel: string[];
}

export interface ModelCheck {
  candidates: Assessment[];
  waiting: Assessment[];
  rejected: Assessment[];
}

export interface Runtime {
  version: string;
  commit: string;
  architectures: Set<string>;
}

export interface Network {
  fetchJson: FetchJson;
  fetchBytes: FetchBytes;
}

export interface Inputs {
  runtime: Runtime;
  context: number;
  listed: string[];
  reviewed: Reviewed;
  since?: string;
}

export function listUrl(author: string): string {
  const expand = ["createdAt", "pipeline_tag", "tags", "cardData", "gguf"].map((field) => `&expand[]=${field}`).join("");
  return `https://huggingface.co/api/models?author=${author}&filter=gguf&sort=createdAt&direction=-1&limit=${LIST_LIMIT}${expand}`;
}

export async function listSource(author: string, since: string, fetchJson: FetchJson): Promise<Listing[]> {
  const listings = (await fetchJson(listUrl(author))) as Listing[];
  const recent = listings.filter((l) => l.createdAt >= since);
  if (listings.length === LIST_LIMIT && recent.length === LIST_LIMIT) {
    throw new Error(`${author} has more than ${LIST_LIMIT} GGUF repositories since ${since}; raise LIST_LIMIT or move MODELS_SINCE`);
  }
  return recent;
}

export function baseModel(listing: Listing): { repo: string; relation?: string } {
  for (const tag of listing.tags ?? []) {
    const match = tag.match(BASE_RELATION);
    if (match && match[1]) return { repo: match[2], relation: match[1] };
  }
  const plain = (listing.tags ?? []).map((t) => t.match(BASE_RELATION)).find((m) => m);
  if (plain) return { repo: plain[2] };
  return { repo: listing.id.replace(/-GGUF$/i, ""), relation: "own" };
}

const author = (repo: string) => repo.split("/")[0];
const nameWords = (repo: string) => repo.split("/")[1].toLowerCase().split(/[-_.\s]+/);
const billions = (count: number) => `${(count / 1e9).toFixed(1)}B`;
const gb = (bytes: number) => `${(bytes / 1024 ** 3).toFixed(1)} GB`;

export function checkSize(listing: Listing): FilterResult {
  const total = listing.gguf?.total;
  if (!total) return { filter: "size", passed: false, detail: "no parameter count" };
  const passed = total >= MIN_PARAMETERS && total <= MAX_PARAMETERS;
  return { filter: "size", passed, detail: `${billions(total)} parameters` };
}

export function checkLicense(listing: Listing): FilterResult {
  const license = listing.cardData?.license ?? listing.tags?.find((t) => t.startsWith("license:"))?.slice("license:".length);
  if (!license) return { filter: "license", passed: false, detail: "no license" };
  return { filter: "license", passed: LICENSES.includes(license), detail: license };
}

export function checkGeneralPurpose(listing: Listing): FilterResult {
  const pipeline = listing.pipeline_tag ?? "none";
  if (!CHAT_PIPELINES.includes(pipeline)) return { filter: "general purpose", passed: false, detail: `pipeline ${pipeline}` };
  const task = nameWords(listing.id).find((w) => SINGLE_TASK_WORDS.includes(w));
  if (task) return { filter: "general purpose", passed: false, detail: `"${task}" in the name` };
  return { filter: "general purpose", passed: true, detail: pipeline };
}

export function checkOriginalWeights(listing: Listing): FilterResult {
  const changed = nameWords(listing.id).find((w) => CHANGED_WEIGHT_WORDS.includes(w));
  if (changed) return { filter: "original weights", passed: false, detail: `"${changed}" in the name` };
  const base = baseModel(listing);
  if (base.relation && !["quantized", "own"].includes(base.relation)) {
    return { filter: "original weights", passed: false, detail: `a ${base.relation} of ${base.repo}` };
  }
  if (!VENDORS.includes(author(base.repo))) {
    return { filter: "original weights", passed: false, detail: `${base.repo} isn't from a listed vendor` };
  }
  return { filter: "original weights", passed: true, detail: base.repo };
}

export function checkArchitecture(listing: Listing, runtime: Runtime): FilterResult {
  const architecture = listing.gguf?.architecture;
  if (!architecture) return { filter: "architecture", passed: false, detail: "no architecture" };
  const passed = runtime.architectures.has(architecture);
  return { filter: "architecture", passed, detail: passed ? architecture : `${architecture}, not in llama-cpp-2 ${runtime.version}` };
}

export function checkChatTemplate(listing: Listing): FilterResult {
  if (!listing.gguf?.chat_template) return { filter: "chat template", passed: false, detail: "no chat template" };
  return { filter: "chat template", passed: true, detail: "not checked: rendering needs minijinja, so the benchmark checks it" };
}

export function firstFilters(listing: Listing): FilterResult[] {
  const results: FilterResult[] = [];
  for (const check of [checkSize, checkLicense, checkGeneralPurpose, checkOriginalWeights]) {
    const result = check(listing);
    results.push(result);
    if (!result.passed) break;
  }
  return results;
}

export function publisherRank(repo: string, base: string): number {
  if (author(repo) === author(base)) return 0;
  const rank = ["ggml-org", "unsloth"].indexOf(author(repo));
  return rank === -1 ? 3 : rank + 1;
}

export interface TreeEntry {
  type: string;
  path: string;
  size: number;
}

export function pickFile(repo: string, tree: TreeEntry[]): TreeEntry | undefined {
  const files = tree.filter((e) => e.type === "file" && /\.gguf$/i.test(e.path) && !/mmproj|-\d+-of-\d+/i.test(e.path));
  const qat = nameWords(repo).includes("qat");
  const preferred = [/UD-Q4_K_XL\.gguf$/i, ...(qat ? [/Q4_0\.gguf$/i] : []), /(?<!UD-)Q4_K_M\.gguf$/i];
  for (const pattern of preferred) {
    const file = files.find((f) => pattern.test(f.path));
    if (file) return file;
  }
  return undefined;
}

export async function readShape(url: string, fetchBytes: FetchBytes) {
  for (const length of HEADER_READS) {
    try {
      return readAttentionShape(await fetchBytes(url, length));
    } catch (error) {
      if (!(error instanceof TruncatedHeader)) throw error;
    }
  }
  throw new TruncatedHeader(HEADER_READS[HEADER_READS.length - 1]);
}

export async function checkMemory(repo: string, file: TreeEntry, context: number, fetchBytes: FetchBytes): Promise<FilterResult> {
  let cache: number;
  try {
    const shape = await readShape(`https://huggingface.co/${repo}/resolve/main/${file.path}`, fetchBytes);
    cache = kvCacheBytes(shape, context);
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    return { filter: "memory", passed: true, detail: `not checked: ${reason}, so the benchmark decides` };
  }
  const total = file.size + cache;
  const parts = `${gb(file.size)} file and ${gb(cache)} cache at ${context.toLocaleString("en-US")} tokens`;
  if (total <= BUDGET_BYTES) return { filter: "memory", passed: true, detail: `${gb(total)}: ${parts}` };
  if (total <= NEAR_BUDGET_BYTES) {
    return { filter: "memory", passed: true, detail: `${gb(total)}: ${parts}; near the budget, so the benchmark decides` };
  }
  return { filter: "memory", passed: false, detail: `${gb(total)}: ${parts}` };
}

export async function checkModels(sources: string[], inputs: Inputs, network: Network): Promise<ModelCheck> {
  const skipped = new Set([...inputs.listed, ...inputs.reviewed.models.map((m) => m.repo)]);
  const listedBases = new Set<string>();
  for (const repo of inputs.listed) {
    const listing = (await network.fetchJson(`https://huggingface.co/api/models/${repo}?expand[]=tags`)) as Listing;
    listedBases.add(baseModel({ ...listing, id: repo }).repo);
  }
  const seen = new Map<string, Listing>();
  for (const source of sources) {
    for (const listing of await listSource(source, inputs.since ?? MODELS_SINCE, network.fetchJson)) {
      if (!skipped.has(listing.id) && !listedBases.has(baseModel(listing).repo)) seen.set(listing.id, listing);
    }
  }

  const check: ModelCheck = { candidates: [], waiting: [], rejected: [] };
  const groups = new Map<string, { listing: Listing; results: FilterResult[] }[]>();
  for (const listing of seen.values()) {
    const results = firstFilters(listing);
    const base = baseModel(listing).repo;
    if (results.some((r) => !r.passed)) {
      check.rejected.push({ repo: listing.id, createdAt: listing.createdAt, base, results, sameModel: [] });
      continue;
    }
    groups.set(base, [...(groups.get(base) ?? []), { listing, results }]);
  }

  for (const [base, group] of groups) {
    group.sort((a, b) => publisherRank(a.listing.id, base) - publisherRank(b.listing.id, base));
    const preferred = group[0];
    const architecture = checkArchitecture(preferred.listing, inputs.runtime);
    const assessment = (chosen: Listing, results: FilterResult[], file?: string): Assessment => ({
      repo: chosen.id,
      createdAt: chosen.createdAt,
      base,
      results,
      file,
      sameModel: group.map((g) => g.listing.id).filter((id) => id !== chosen.id),
    });
    if (!architecture.passed) {
      check.waiting.push(assessment(preferred.listing, [...preferred.results, architecture]));
      continue;
    }
    let chosen: { listing: Listing; results: FilterResult[]; file: TreeEntry } | undefined;
    for (const { listing, results } of group) {
      const tree = (await network.fetchJson(`https://huggingface.co/api/models/${listing.id}/tree/main`)) as TreeEntry[];
      const file = pickFile(listing.id, tree);
      if (file) {
        chosen = { listing, results, file };
        break;
      }
    }
    if (!chosen) {
      const noFile: FilterResult = { filter: "memory", passed: false, detail: "no UD-Q4_K_XL, Q4_K_M, or QAT Q4_0 file" };
      check.rejected.push(assessment(preferred.listing, [...preferred.results, architecture, noFile]));
      continue;
    }
    const results = [...chosen.results, checkArchitecture(chosen.listing, inputs.runtime)];
    const memory = await checkMemory(chosen.listing.id, chosen.file, inputs.context, network.fetchBytes);
    results.push(memory);
    if (memory.passed) results.push(checkChatTemplate(chosen.listing));
    const target = results.every((r) => r.passed) ? check.candidates : check.rejected;
    target.push(assessment(chosen.listing, results, chosen.file.path));
  }
  return check;
}

export function readArchitectures(source: string): Set<string> {
  const names = [...source.matchAll(/\{\s*LLM_ARCH_\w+,\s*"([\w.-]+)"\s*\}/g)].map((m) => m[1]);
  if (names.length === 0) throw new Error("found no architecture names in llama-arch.cpp; has its format changed?");
  return new Set(names);
}

interface Contents {
  type: string;
  sha: string;
  encoding?: string;
  content?: string;
}

export async function readRuntime(version: string, fetchJson: FetchJson): Promise<Runtime> {
  const submodule = (await fetchJson(
    `https://api.github.com/repos/utilityai/llama-cpp-rs/contents/llama-cpp-sys-2/llama.cpp?ref=${version}`,
  )) as Contents;
  if (submodule.type !== "submodule") throw new Error(`llama-cpp-rs ${version} has no llama.cpp submodule; has its layout changed?`);
  const file = (await fetchJson(
    `https://api.github.com/repos/ggml-org/llama.cpp/contents/src/llama-arch.cpp?ref=${submodule.sha}`,
  )) as Contents;
  if (file.encoding !== "base64" || !file.content) throw new Error("GitHub didn't return llama-arch.cpp as base64");
  const source = Buffer.from(file.content, "base64").toString("utf8");
  return { version, commit: submodule.sha, architectures: readArchitectures(source) };
}

export function readMaxContext(llama: string): number {
  const match = llama.match(/^pub const MAX_CONTEXT: usize = ([\d_]+);/m);
  if (!match) throw new Error("llm/llama.rs has no MAX_CONTEXT");
  return Number(match[1].replaceAll("_", ""));
}

const cell = (text: string) => text.replaceAll("|", "\\|").replaceAll("\n", " ");
const repoLink = (repo: string) => `[\`${repo}\`](https://huggingface.co/${repo})`;
const detail = (a: Assessment, filter: Filter) => cell(a.results.find((r) => r.filter === filter)?.detail ?? "");

export function renderModelReport(check: ModelCheck, runtime: Runtime): string {
  if (check.candidates.length === 0 && check.waiting.length === 0) return "";
  const lines = [
    "The weekly model check (`.github/workflows/upstream.yml`) found new GGUF repositories that pass the filters in part 2 of [`docs/decisions/20261212-finding-and-evaluating-models.md`](https://github.com/tapresle/Earshot-Notes/blob/main/docs/decisions/20261212-finding-and-evaluating-models.md). Part 3 says which ones to benchmark. After you decide, add each repository to the `models` list in `scripts/upstream/reviewed.json`. Then it doesn't come back. This issue updates itself each week and closes when nothing is new.",
    "",
  ];
  const sameModel = (a: Assessment) => cell(a.sameModel.map((r) => `\`${r}\``).join(", "));
  if (check.candidates.length > 0) {
    lines.push(
      "## Candidates",
      "",
      "| Repository | File | Parameters | License | Architecture | Memory estimate | Chat template | Same model from |",
      "| --- | --- | --- | --- | --- | --- | --- | --- |",
      ...check.candidates.map(
        (a) =>
          `| ${repoLink(a.repo)} | \`${a.file}\` | ${detail(a, "size")} | ${detail(a, "license")} | ${detail(a, "architecture")} | ${detail(a, "memory")} | ${detail(a, "chat template")} | ${sameModel(a)} |`,
      ),
      "",
    );
  }
  if (check.waiting.length > 0) {
    lines.push(
      "## Waiting for the runtime",
      "",
      `The bundled llama.cpp (\`llama-cpp-2\` ${runtime.version}, [\`${runtime.commit.slice(0, 7)}\`](https://github.com/ggml-org/llama.cpp/tree/${runtime.commit})) can't load these architectures yet.`,
      "",
      "| Repository | Architecture | Parameters | License | Same model from |",
      "| --- | --- | --- | --- | --- |",
      ...check.waiting.map(
        (a) => `| ${repoLink(a.repo)} | ${detail(a, "architecture")} | ${detail(a, "size")} | ${detail(a, "license")} | ${sameModel(a)} |`,
      ),
      "",
    );
  }
  if (check.rejected.length > 0) {
    const newest = check.rejected.toSorted((a, b) => b.createdAt.localeCompare(a.createdAt)).slice(0, REJECTED_SHOWN);
    const hidden = check.rejected.length - newest.length;
    lines.push(
      `<details><summary>Rejected by the filters (${check.rejected.length})</summary>`,
      "",
      "| Repository | Created | Filter | Reason |",
      "| --- | --- | --- | --- |",
      ...newest.map((a) => {
        const failed = a.results.find((r) => !r.passed);
        return `| ${repoLink(a.repo)} | ${a.createdAt.slice(0, 10)} | ${failed?.filter ?? ""} | ${cell(failed?.detail ?? "")} |`;
      }),
      "",
      ...(hidden > 0 ? [`The ${hidden} older ones aren't shown.`, ""] : []),
      "</details>",
      "",
    );
  }
  return lines.join("\n");
}

const USER_AGENT = "Earshot upstream check (github.com/tapresle/Earshot-Notes)";

const fetchJson: FetchJson = async (url) => {
  const response = await fetch(url, { headers: { "User-Agent": USER_AGENT } });
  if (!response.ok) throw new Error(`${url} returned ${response.status}`);
  return response.json();
};

const fetchBytes: FetchBytes = async (url, length) => {
  const response = await fetch(url, { headers: { "User-Agent": USER_AGENT, Range: `bytes=0-${length - 1}` } });
  if (response.status !== 206) {
    await response.body?.cancel();
    throw new Error(`${url} returned ${response.status} to a range request`);
  }
  return new Uint8Array(await response.arrayBuffer());
};

async function main() {
  const root = new URL("../../", import.meta.url);
  const read = (path: string) => readFile(new URL(path, root), "utf8");
  const crate = readCratePin(await read("src-tauri/Cargo.lock"), "llama-cpp-2");
  const runtime = await readRuntime(crate.version, fetchJson);
  const inputs: Inputs = {
    runtime,
    context: readMaxContext(await read("src-tauri/src/llm/llama.rs")),
    listed: readModelPins(await read("src-tauri/src/models/mod.rs")).map((p) => p.repo),
    reviewed: JSON.parse(await read("scripts/upstream/reviewed.json")) as Reviewed,
  };
  const check = await checkModels([...VENDORS, ...GGUF_PUBLISHERS], inputs, { fetchJson, fetchBytes });
  process.stdout.write(renderModelReport(check, runtime));
}

if (import.meta.main) {
  await main();
}
