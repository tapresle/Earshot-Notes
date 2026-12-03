import { describe, expect, it } from "vitest";
import shared from "../../../src-tauri/tests/fixtures/shared/summary-instructions.json";
import { instructionLength } from "./instructionLength";

describe("instructionLength", () => {
  it.each(shared.lengths)("counts $text the way the core does", ({ text, length }) => {
    expect(instructionLength(text)).toBe(length);
  });
});
