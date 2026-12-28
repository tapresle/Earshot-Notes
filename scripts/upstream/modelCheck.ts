import type { FilterResult } from "./filters.ts";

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
