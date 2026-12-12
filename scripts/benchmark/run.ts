import { spawnSync } from "node:child_process";
import { appendFileSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

export const BUDGET_BYTES = 10 * 1024 ** 3;

export const PAD_MINUTES = [0, 60, 120];

export const summaryTokens = (context: number) => Math.min(Math.floor(context / 4), 4096);

export interface Machine {
  chip: string;
  memoryBytes: number;
  macos: string;
}

export interface Run {
  model: string;
  fixture: string;
  pad_minutes: number;
  load_seconds: number;
  context_size: number;
  prompt_tokens: number;
  parts: number;
  first_text_seconds: number | null;
  total_seconds: number;
  output_tokens: number;
  writing_tokens_per_second: number | null;
  found: number;
  expected: number;
  machine: Machine;
  peak_resident_bytes: number;
  peak_footprint_bytes: number;
}

export interface ChatRun {
  kind: "chat";
  model: string;
  fixture: string;
  question: string;
  pad_minutes: number;
  context_size: number;
  sources_total: number;
  sources_sent: number;
  first_text_seconds: number | null;
  total_seconds: number;
  answerable: boolean;
  refused: boolean;
  found: number;
  expected: number;
  forbidden: string[];
  cited: number;
  cited_right: number;
  machine: Machine;
}

export function parseTimeFigure(timeOutput: string, label: string): number {
  const line = timeOutput.split("\n").find((l) => l.trim().endsWith(label));
  const value = line ? Number(line.trim().split(/\s+/)[0]) : NaN;
  if (!Number.isFinite(value)) {
    throw new Error(`no ${label} in the time output`);
  }
  return value;
}

export function contextUsed(run: Run): number {
  return run.parts > 0
    ? run.context_size
    : Math.min(run.prompt_tokens + summaryTokens(run.context_size), run.context_size);
}

export interface MemoryFit {
  baseBytes: number;
  bytesPerToken: number;
}

export function fitMemory(runs: Run[]): MemoryFit | null {
  const points = runs.map((run) => [contextUsed(run), run.peak_resident_bytes] as const);
  const n = points.length;
  const meanX = points.reduce((sum, [x]) => sum + x, 0) / n;
  const meanY = points.reduce((sum, [, y]) => sum + y, 0) / n;
  const sxx = points.reduce((sum, [x]) => sum + (x - meanX) ** 2, 0);
  if (n < 2 || sxx === 0) {
    return null;
  }
  const sxy = points.reduce((sum, [x, y]) => sum + (x - meanX) * (y - meanY), 0);
  const bytesPerToken = sxy / sxx;
  return { baseBytes: meanY - bytesPerToken * meanX, bytesPerToken };
}

const gb = (bytes: number) => `${(bytes / 1024 ** 3).toFixed(1)} GB`;
const seconds = (value: number | null) => (value === null ? "" : `${value.toFixed(1)} s`);

const machineName = (machine: Machine) => `${machine.chip}, ${gb(machine.memoryBytes)}, macOS ${machine.macos}`;

function groupBy<T>(items: T[], key: (item: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const item of items) {
    groups.set(key(item), [...(groups.get(key(item)) ?? []), item]);
  }
  return groups;
}

const sum = <T>(items: T[], value: (item: T) => number) => items.reduce((total, item) => total + value(item), 0);

export function renderChat(chats: ChatRun[]): string[] {
  const out = [
    "| Model | Facts found | Forbidden text | Right citations | Answers with a right citation | Refused when it can't answer | Refused when it could answer | First text (2 h) |",
    "|---|---|---|---|---|---|---|---|",
  ];
  for (const [model, runs] of groupBy(chats, (chat) => chat.model)) {
    const answerable = runs.filter((run) => run.answerable);
    const unanswerable = runs.filter((run) => !run.answerable);
    const longest = runs.filter((run) => run.pad_minutes === Math.max(...PAD_MINUTES));
    const firstText = longest.length
      ? seconds(sum(longest, (run) => run.first_text_seconds ?? run.total_seconds) / longest.length)
      : "";
    out.push(
      `| ${model} | ${sum(answerable, (run) => run.found)} of ${sum(answerable, (run) => run.expected)} | ${sum(runs, (run) => run.forbidden.length)} | ${sum(runs, (run) => run.cited_right)} of ${sum(runs, (run) => run.cited)} | ${answerable.filter((run) => run.cited_right > 0).length} of ${answerable.length} | ${unanswerable.filter((run) => run.refused).length} of ${unanswerable.length} | ${answerable.filter((run) => run.refused).length} of ${answerable.length} | ${firstText} |`,
    );
  }
  return out;
}

export function renderReport(runs: Run[], chats: ChatRun[] = []): string {
  const out: string[] = [];
  const chatsByMachine = groupBy(chats, (chat) => machineName(chat.machine));
  for (const [machine, machineRuns] of groupBy(runs, (run) => machineName(run.machine))) {
    out.push(`## ${machine}`, "");
    out.push(
      "| Model | Context limit | Peak memory (short / 1 h / 2 h) | Per 1K tokens of context | Peak at the limit (estimated) | Within 10 GB | Writing speed | First text (2 h) | Specifics kept |",
      "|---|---|---|---|---|---|---|---|---|",
    );
    for (const [model, modelRuns] of groupBy(machineRuns, (run) => run.model)) {
      const limit = modelRuns[0].context_size;
      const peaks = PAD_MINUTES.map((pad) => {
        const atPad = modelRuns.filter((run) => run.pad_minutes === pad);
        return atPad.length === 0 ? "" : gb(Math.max(...atPad.map((run) => run.peak_resident_bytes)));
      }).join(" / ");
      const fit = fitMemory(modelRuns);
      const measuredMax = Math.max(...modelRuns.map((run) => run.peak_resident_bytes));
      const atLimit = fit ? Math.max(fit.baseBytes + fit.bytesPerToken * limit, measuredMax) : measuredMax;
      const speeds = modelRuns.flatMap((run) => run.writing_tokens_per_second ?? []);
      const speed = speeds.length ? `${(speeds.reduce((a, b) => a + b, 0) / speeds.length).toFixed(0)} tokens/s` : "";
      const longest = modelRuns.filter((run) => run.pad_minutes === Math.max(...PAD_MINUTES));
      const firstText = longest.length
        ? seconds(Math.max(...longest.map((run) => run.first_text_seconds ?? run.total_seconds)))
        : "";
      const found = modelRuns.reduce((sum, run) => sum + run.found, 0);
      const expected = modelRuns.reduce((sum, run) => sum + run.expected, 0);
      out.push(
        `| ${model} | ${limit.toLocaleString("en-US")} | ${peaks} | ${fit ? `${((fit.bytesPerToken * 1024) / 1024 ** 2).toFixed(0)} MB` : ""} | ${gb(atLimit)} | ${atLimit <= BUDGET_BYTES ? "Yes" : "No"} | ${speed} | ${firstText} | ${found} of ${expected} |`,
      );
    }
    out.push("");
    const machineChats = chatsByMachine.get(machine);
    if (machineChats) {
      out.push("### Chat", "", ...renderChat(machineChats), "");
    }
  }
  return out.join("\n");
}

function sh(command: string, args: string[]): string {
  const result = spawnSync(command, args, { encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed: ${result.stderr}`);
  }
  return result.stdout.trim();
}

function machine(): Machine {
  return {
    chip: sh("sysctl", ["-n", "machdep.cpu.brand_string"]),
    memoryBytes: Number(sh("sysctl", ["-n", "hw.memsize"])),
    macos: sh("sw_vers", ["-productVersion"]),
  };
}

export function readRuns(text: string): { runs: Run[]; chats: ChatRun[] } {
  const lines = text
    .split("\n")
    .filter((line) => line.trim())
    .map((line) => JSON.parse(line) as Run | ChatRun);
  return {
    runs: lines.filter((line): line is Run => !("kind" in line)),
    chats: lines.filter((line): line is ChatRun => "kind" in line && line.kind === "chat"),
  };
}

function report(path: string): string {
  const { runs, chats } = readRuns(readFileSync(path, "utf8"));
  return renderReport(runs, chats);
}

function main() {
  const root = fileURLToPath(new URL("../../", import.meta.url));
  const tauri = join(root, "src-tauri");
  const args = process.argv.slice(2);
  const option = (name: string) => {
    const at = args.indexOf(name);
    return at === -1 ? undefined : args.splice(at, 2)[1];
  };
  const reportPath = option("--report");
  if (reportPath) {
    process.stdout.write(report(reportPath));
    return;
  }
  const today = new Date().toISOString().slice(0, 10).replaceAll("-", "");
  const out = option("--out") ?? join(root, `docs/benchmarks/${today}-models.jsonl`);
  const modelsDir = join(tauri, "tests/models");
  const models = args.length
    ? args
    : readdirSync(modelsDir)
        .filter((name) => name.endsWith(".gguf") && !name.startsWith("smollm2"))
        .sort()
        .map((name) => join(modelsDir, name));
  const fixturesDir = join(tauri, "tests/fixtures/meetings");
  const fixtures = readdirSync(fixturesDir)
    .filter((name) => name.endsWith(".json"))
    .sort()
    .map((name) => join(fixturesDir, name));

  sh("cargo", [
    "build",
    "--release",
    "--example",
    "summary_eval",
    "--example",
    "chat_eval",
    "--manifest-path",
    join(tauri, "Cargo.toml"),
  ]);
  const binary = join(tauri, "target/release/examples/summary_eval");
  const chatBinary = join(tauri, "target/release/examples/chat_eval");
  const thisMachine = machine();
  for (const model of models) {
    for (const pad of PAD_MINUTES) {
      for (const fixture of fixtures) {
        process.stderr.write(`${basename(model)}, ${basename(fixture)}, padded ${pad} minutes\n`);
        const result = spawnSync(
          "/usr/bin/time",
          ["-l", binary, "--json", "--noisy", "--pad", String(pad), "--model", model, fixture],
          { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
        );
        if (result.status !== 0) {
          throw new Error(`summary_eval failed: ${result.stderr}`);
        }
        const run: Run = {
          ...(JSON.parse(result.stdout.trim()) as Omit<
            Run,
            "machine" | "peak_resident_bytes" | "peak_footprint_bytes"
          >),
          machine: thisMachine,
          peak_resident_bytes: parseTimeFigure(result.stderr, "maximum resident set size"),
          peak_footprint_bytes: parseTimeFigure(result.stderr, "peak memory footprint"),
        };
        appendFileSync(out, `${JSON.stringify(run)}\n`);
        const chat = spawnSync(
          chatBinary,
          ["--json", "--noisy", "--pad", String(pad), "--model", model, fixture],
          { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
        );
        if (chat.status !== 0) {
          throw new Error(`chat_eval failed: ${chat.stderr}`);
        }
        for (const line of chat.stdout.trim().split("\n")) {
          const answer: ChatRun = {
            ...(JSON.parse(line) as Omit<ChatRun, "kind" | "machine">),
            kind: "chat",
            machine: thisMachine,
          };
          appendFileSync(out, `${JSON.stringify(answer)}\n`);
        }
      }
    }
  }
  process.stdout.write(report(out));
}

if (import.meta.main) {
  main();
}
