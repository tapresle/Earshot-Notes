import { describe, expect, it } from "vitest";
import shared from "../../../src-tauri/tests/fixtures/shared/partial-summary.json";
import { partialSummaryLine } from "./partialSummary";

describe("partialSummaryLine", () => {
  it.each(shared)("writes $uptoMs ms the same as the export", ({ uptoMs, line }) => {
    expect(partialSummaryLine(uptoMs)).toBe(line);
  });
});
