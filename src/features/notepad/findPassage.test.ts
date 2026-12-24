import { describe, expect, it } from "vitest";
import { findPassage } from "./findPassage";

const found = (text: string, passage: string) => {
  const { start, end } = findPassage(text, passage);
  return [start, text.slice(start, end)];
};

describe("findPassage", () => {
  it("prefers a whole line over the same words inside an earlier line", () => {
    expect(found("budget review\nbudget", "budget")).toEqual([14, "budget"]);
    expect(found("- budget\n  - budget\n", "  - budget")).toEqual([9, "  - budget"]);
  });

  it("finds a passage inside a line, or over several lines", () => {
    expect(found("The budget moves", "budget")).toEqual([4, "budget"]);
    expect(found("one\ntwo\nthree", "two\nthree")).toEqual([4, "two\nthree"]);
  });

  it("selects nothing at the start when the passage is gone", () => {
    expect(found("agenda", "budget")).toEqual([0, ""]);
  });
});
