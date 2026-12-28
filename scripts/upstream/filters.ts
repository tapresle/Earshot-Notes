import { BUDGET_BYTES } from "../benchmark/run.ts";
import { kvCacheBytes, readAttentionShape, TruncatedHeader } from "./gguf.ts";
import { author, baseModel, type Listing, nameWords } from "./listings.ts";
import type { FetchBytes } from "./network.ts";
import type { Runtime } from "./runtime.ts";

export const VENDORS = ["Qwen", "google", "mistralai", "ibm-granite", "microsoft", "CohereLabs"];
export const MIN_PARAMETERS = 1.9e9;
export const MAX_PARAMETERS = 10.5e9;
export const LICENSES = ["apache-2.0", "mit"];
export const NEAR_BUDGET_BYTES = BUDGET_BYTES * 1.2;
export const HEADER_READS = [64 * 1024, 1024 * 1024, 8 * 1024 * 1024];

const CHAT_PIPELINES = ["text-generation", "image-text-to-text"];
const SINGLE_TASK_WORDS = ["coder", "code", "math", "embedding", "reranker", "guard", "summarizer", "summarization", "ocr", "translate", "translation", "base"];
const CHANGED_WEIGHT_WORDS = ["uncensored", "lora", "mlx", "coder", "hermes"];

export type Filter = "size" | "license" | "general purpose" | "original weights" | "architecture" | "memory" | "chat template";

export interface FilterResult {
  filter: Filter;
  passed: boolean;
  detail: string;
}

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
