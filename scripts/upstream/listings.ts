import type { FetchJson } from "./network.ts";

export const LIST_LIMIT = 1000;

const BASE_RELATION = /^base_model:(?:(adapter|finetune|merge|quantized):)?(.+)$/;

export interface Listing {
  id: string;
  createdAt: string;
  pipeline_tag?: string;
  tags?: string[];
  cardData?: { license?: string };
  gguf?: { total?: number; architecture?: string; chat_template?: string };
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

export const author = (repo: string) => repo.split("/")[0];

export const nameWords = (repo: string) => repo.split("/")[1].toLowerCase().split(/[-_.\s]+/);
