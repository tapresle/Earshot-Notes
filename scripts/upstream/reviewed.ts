export interface Reviewed {
  files: { repo: string; path: string; sha256: string; reason: string; date: string }[];
  crates: { name: string; version: string; reason: string; date: string }[];
  releases: { repo: string; tag: string; reason: string; date: string }[];
  models: ReviewedModel[];
}

export const MODEL_OUTCOMES = ["benchmarked", "rejected", "waiting for the runtime"] as const;

export interface ReviewedModel {
  repo: string;
  outcome: (typeof MODEL_OUTCOMES)[number];
  reason: string;
  date: string;
}

export const NOTHING_REVIEWED: Reviewed = { files: [], crates: [], releases: [], models: [] };
