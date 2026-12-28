import type { FetchJson } from "./network.ts";

export interface Runtime {
  version: string;
  commit: string;
  architectures: Set<string>;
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
