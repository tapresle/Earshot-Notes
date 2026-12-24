import { describe, expect, it } from "vitest";
import markedLines from "../../../src-tauri/tests/fixtures/shared/marked-lines.json";
import { isMarked } from "./isMarked";

describe("isMarked", () => {
  it.each(markedLines.lines)("agrees with the core on a line from $startMs to $endMs", ({ startMs, endMs, marked }) => {
    expect(isMarked([markedLines.mark], startMs, endMs)).toBe(marked);
  });

  it("marks nothing without a mark", () => {
    expect(isMarked([], 0, 4_000)).toBe(false);
  });
});
