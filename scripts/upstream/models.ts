import { readFile } from "node:fs/promises";
import {
  checkArchitecture,
  checkChatTemplate,
  checkMemory,
  type FilterResult,
  firstFilters,
  pickFile,
  type TreeEntry,
  VENDORS,
} from "./filters.ts";
import { author, baseModel, type Listing, listSource } from "./listings.ts";
import { renderModelReport } from "./modelReport.ts";
import { type FetchBytes, fetchBytes, type FetchJson, fetchJson } from "./network.ts";
import { readCratePin, readModelPins } from "./pins.ts";
import type { Reviewed } from "./reviewed.ts";
import { readMaxContext, readRuntime, type Runtime } from "./runtime.ts";

export const GGUF_PUBLISHERS = ["ggml-org", "unsloth", "AtomicChat"];
export const MODELS_SINCE = "2026-11-01";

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

export function publisherRank(repo: string, base: string): number {
  if (author(repo) === author(base)) return 0;
  const rank = ["ggml-org", "unsloth"].indexOf(author(repo));
  return rank === -1 ? 3 : rank + 1;
}

interface Filtered {
  listing: Listing;
  results: FilterResult[];
}

interface WithFile extends Filtered {
  file: TreeEntry;
}

export async function checkModels(sources: string[], inputs: Inputs, network: Network): Promise<ModelCheck> {
  const check: ModelCheck = { candidates: [], waiting: [], rejected: [] };
  const groups = new Map<string, Filtered[]>();
  for (const listing of await findNewListings(sources, inputs, network)) {
    const results = firstFilters(listing);
    const base = baseModel(listing).repo;
    if (results.every((r) => r.passed)) {
      groups.set(base, [...(groups.get(base) ?? []), { listing, results }]);
    } else {
      check.rejected.push({ repo: listing.id, createdAt: listing.createdAt, base, results, sameModel: [] });
    }
  }
  for (const [base, group] of groups) {
    const { outcome, assessment } = await assessGroup(base, group, inputs, network);
    check[outcome].push(assessment);
  }
  return check;
}

async function findNewListings(sources: string[], inputs: Inputs, network: Network): Promise<Listing[]> {
  const skipped = new Set([...inputs.listed, ...inputs.reviewed.models.map((m) => m.repo)]);
  const listedBases = await readListedBases(inputs.listed, network.fetchJson);
  const found = new Map<string, Listing>();
  for (const source of sources) {
    for (const listing of await listSource(source, inputs.since ?? MODELS_SINCE, network.fetchJson)) {
      if (!skipped.has(listing.id) && !listedBases.has(baseModel(listing).repo)) found.set(listing.id, listing);
    }
  }
  return [...found.values()];
}

async function readListedBases(listed: string[], fetchJson: FetchJson): Promise<Set<string>> {
  const listedBases = new Set<string>();
  for (const repo of listed) {
    const listing = (await fetchJson(`https://huggingface.co/api/models/${repo}?expand[]=tags`)) as Listing;
    listedBases.add(baseModel({ ...listing, id: repo }).repo);
  }
  return listedBases;
}

async function assessGroup(
  base: string,
  group: Filtered[],
  inputs: Inputs,
  network: Network,
): Promise<{ outcome: keyof ModelCheck; assessment: Assessment }> {
  const ranked = group.toSorted((a, b) => publisherRank(a.listing.id, base) - publisherRank(b.listing.id, base));
  const preferred = ranked[0];
  const assess = (listing: Listing, results: FilterResult[], file?: string): Assessment => ({
    repo: listing.id,
    createdAt: listing.createdAt,
    base,
    results,
    file,
    sameModel: ranked.map((g) => g.listing.id).filter((id) => id !== listing.id),
  });

  const architecture = checkArchitecture(preferred.listing, inputs.runtime);
  if (!architecture.passed) {
    return { outcome: "waiting", assessment: assess(preferred.listing, [...preferred.results, architecture]) };
  }
  const chosen = await firstWithFile(ranked, network.fetchJson);
  if (!chosen) {
    const noFile: FilterResult = { filter: "memory", passed: false, detail: "no UD-Q4_K_XL, Q4_K_M, or QAT Q4_0 file" };
    return { outcome: "rejected", assessment: assess(preferred.listing, [...preferred.results, architecture, noFile]) };
  }
  const memory = await checkMemory(chosen.listing.id, chosen.file, inputs.context, network.fetchBytes);
  const results = [...chosen.results, checkArchitecture(chosen.listing, inputs.runtime), memory];
  if (memory.passed) results.push(checkChatTemplate(chosen.listing));
  return {
    outcome: results.every((r) => r.passed) ? "candidates" : "rejected",
    assessment: assess(chosen.listing, results, chosen.file.path),
  };
}

async function firstWithFile(group: Filtered[], fetchJson: FetchJson): Promise<WithFile | undefined> {
  for (const { listing, results } of group) {
    const tree = (await fetchJson(`https://huggingface.co/api/models/${listing.id}/tree/main`)) as TreeEntry[];
    const file = pickFile(listing.id, tree);
    if (file) return { listing, results, file };
  }
  return undefined;
}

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
