import type { Filter } from "./filters.ts";
import type { Assessment, ModelCheck } from "./models.ts";
import type { Runtime } from "./runtime.ts";

export const REJECTED_SHOWN = 100;

const cell = (text: string) => text.replaceAll("|", "\\|").replaceAll("\n", " ");
const repoLink = (repo: string) => `[\`${repo}\`](https://huggingface.co/${repo})`;
const detail = (a: Assessment, filter: Filter) => cell(a.results.find((r) => r.filter === filter)?.detail ?? "");

const sameModel = (a: Assessment) => cell(a.sameModel.map((r) => `\`${r}\``).join(", "));

export function renderModelReport(check: ModelCheck, runtime: Runtime): string {
  if (check.candidates.length === 0 && check.waiting.length === 0) return "";
  return [    "The weekly model check (`.github/workflows/upstream.yml`) found new GGUF repositories that pass the filters in part 2 of [`docs/decisions/process/finding-and-evaluating-models.md`](https://github.com/tapresle/Earshot-Notes/blob/main/docs/decisions/process/finding-and-evaluating-models.md). Part 3 says which ones to benchmark. After you decide, add each repository to the `models` list in `scripts/upstream/reviewed.json`. Then it doesn't come back. This issue updates itself each week and closes when nothing is new.",
    "",
    ...candidatesTable(check.candidates),
    ...waitingTable(check.waiting, runtime),
    ...rejectedTable(check.rejected),
  ].join("\n");
}

function candidatesTable(candidates: Assessment[]): string[] {
  if (candidates.length === 0) return [];
  return [
      "## Candidates",
      "",
      "| Repository | File | Parameters | License | Architecture | Memory estimate | Chat template | Same model from |",
      "| --- | --- | --- | --- | --- | --- | --- | --- |",
      ...candidates.map(
        (a) =>
          `| ${repoLink(a.repo)} | \`${a.file}\` | ${detail(a, "size")} | ${detail(a, "license")} | ${detail(a, "architecture")} | ${detail(a, "memory")} | ${detail(a, "chat template")} | ${sameModel(a)} |`,
      ),
      "",
  ];
}

function waitingTable(waiting: Assessment[], runtime: Runtime): string[] {
  if (waiting.length === 0) return [];
  return [
      "## Waiting for the runtime",
      "",
      `The bundled llama.cpp (\`llama-cpp-2\` ${runtime.version}, [\`${runtime.commit.slice(0, 7)}\`](https://github.com/ggml-org/llama.cpp/tree/${runtime.commit})) can't load these architectures yet.`,
      "",
      "| Repository | Architecture | Parameters | License | Same model from |",
      "| --- | --- | --- | --- | --- |",
      ...waiting.map(
        (a) => `| ${repoLink(a.repo)} | ${detail(a, "architecture")} | ${detail(a, "size")} | ${detail(a, "license")} | ${sameModel(a)} |`,
      ),
      "",
  ];
}

function rejectedTable(rejected: Assessment[]): string[] {
  if (rejected.length === 0) return [];
    const newest = rejected.toSorted((a, b) => b.createdAt.localeCompare(a.createdAt)).slice(0, REJECTED_SHOWN);
    const hidden = rejected.length - newest.length;
  return [
      `<details><summary>Rejected by the filters (${rejected.length})</summary>`,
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
  ];
}
