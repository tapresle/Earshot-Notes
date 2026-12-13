// @vitest-environment node
import { describe, expect, it } from "vitest";
import { type ChatRun, contextUsed, fitMemory, parseTimeFigure, readRuns, renderReport, type Run } from "./run";

const GB = 1024 ** 3;

const run = (overrides: Partial<Run>): Run => ({
  model: "model-a.gguf",
  fixture: "office-move.json",
  pad_minutes: 0,
  load_seconds: 1,
  context_size: 32_768,
  prompt_tokens: 2000,
  parts: 0,
  first_text_seconds: 1,
  total_seconds: 10,
  output_tokens: 500,
  writing_tokens_per_second: 50,
  found: 12,
  expected: 12,
  machine: { chip: "Apple M5 Max", memoryBytes: 128 * GB, macos: "27.0" },
  peak_resident_bytes: 4 * GB,
  peak_footprint_bytes: GB,
  ...overrides,
});

const chat = (overrides: Partial<ChatRun>): ChatRun => ({
  kind: "chat",
  model: "model-a.gguf",
  fixture: "office-move.json",
  question: "Who books the movers?",
  pad_minutes: 0,
  context_size: 32_768,
  sources_total: 31,
  sources_sent: 31,
  first_text_seconds: 1,
  total_seconds: 2,
  answerable: true,
  refused: false,
  found: 1,
  expected: 1,
  forbidden: [],
  cited: 2,
  cited_right: 1,
  machine: { chip: "Apple M5 Max", memoryBytes: 128 * GB, macos: "27.0" },
  ...overrides,
});

describe("parseTimeFigure", () => {
  const output = [
    "        6.99 real         1.12 user         0.80 sys",
    "          3532013568  maximum resident set size",
    "          3402891264  peak memory footprint",
  ].join("\n");

  it("reads figures from macOS time output", () => {
    expect(parseTimeFigure(output, "maximum resident set size")).toBe(3532013568);
    expect(parseTimeFigure(output, "peak memory footprint")).toBe(3402891264);
  });

  it("fails when the figure is missing", () => {
    expect(() => parseTimeFigure("6.99 real", "peak memory footprint")).toThrow(/peak memory footprint/);
  });
});

describe("contextUsed", () => {
  it("is the prompt plus the room for the notes for one pass", () => {
    expect(contextUsed(run({ prompt_tokens: 2000 }))).toBe(2000 + 4096);
    expect(contextUsed(run({ prompt_tokens: 2000, context_size: 8192 }))).toBe(2000 + 2048);
  });

  it("is the context size when the meeting was condensed", () => {
    expect(contextUsed(run({ prompt_tokens: 40_000, parts: 3, context_size: 16_384 }))).toBe(16_384);
  });
});

describe("fitMemory", () => {
  it("separates fixed memory from memory per token", () => {
    const fit = fitMemory([
      run({ prompt_tokens: 2000, peak_resident_bytes: 3 * GB + 6096 * 100_000 }),
      run({ prompt_tokens: 20_000, peak_resident_bytes: 3 * GB + 24_096 * 100_000 }),
    ]);

    expect(fit?.bytesPerToken).toBeCloseTo(100_000);
    expect(fit?.baseBytes).toBeCloseTo(3 * GB);
  });

  it("needs two different contexts", () => {
    expect(fitMemory([run({})])).toBeNull();
    expect(fitMemory([run({}), run({ fixture: "billing-incident.json" })])).toBeNull();
  });
});

describe("renderReport", () => {
  it("estimates the peak at the context limit and compares it with the budget", () => {
    const runs = [
      run({ prompt_tokens: 2000, peak_resident_bytes: 3 * GB + 6096 * 200_000 }),
      run({ pad_minutes: 120, prompt_tokens: 20_000, peak_resident_bytes: 3 * GB + 24_096 * 200_000 }),
      run({ model: "model-b.gguf", context_size: 8192, peak_resident_bytes: 11 * GB }),
    ];

    const report = renderReport(runs);

    expect(report).toContain("## Apple M5 Max, 128.0 GB, macOS 27.0");
    expect(report).toMatch(/\| model-a\.gguf \| 32,768 \| 4\.1 GB \/ {2}\/ 7\.5 GB \| 195 MB \| 9\.1 GB \| Yes \|/);
    expect(report).toMatch(/\| model-b\.gguf \| 8,192 \| 11\.0 GB \/ {2}\/ {2}\| {2}\| 11\.0 GB \| No \|/);
  });
});

describe("chat in the report", () => {
  it("adds a chat table for each model under its machine", () => {
    const chats = [
      chat({}),
      chat({ found: 0, expected: 2, forbidden: ["503"], cited: 1, cited_right: 0, pad_minutes: 120, first_text_seconds: 3 }),
      chat({ answerable: false, refused: true, expected: 0, found: 0, cited: 0, cited_right: 0 }),
      chat({ answerable: false, refused: false, expected: 0, found: 0, cited: 3, cited_right: 0 }),
      chat({ refused: true, found: 0, cited: 0, cited_right: 0, pad_minutes: 120, first_text_seconds: null, total_seconds: 5 }),
    ];

    const report = renderReport([run({})], chats);

    expect(report).toContain("### Chat");
    expect(report).toContain("| model-a.gguf | 1 of 4 | 1 | 1 of 6 | 1 of 3 | 1 of 2 | 1 of 3 | 4.0 s |");
  });

  it("leaves out the chat table when the results have no chat", () => {
    expect(renderReport([run({})])).not.toContain("### Chat");
  });

  it("reads summary and chat lines from one file, including files from before chat", () => {
    const text = [JSON.stringify(run({})), JSON.stringify(chat({})), "", JSON.stringify(run({ model: "model-b.gguf" }))].join(
      "\n",
    );

    const { runs, chats } = readRuns(text);

    expect(runs.map((r) => r.model)).toEqual(["model-a.gguf", "model-b.gguf"]);
    expect(chats).toHaveLength(1);
  });
});
