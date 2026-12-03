import { describe, expect, it } from "vitest";
import type { SummaryInstructions } from "../lib/api";
import instructions from "../../src-tauri/tests/fixtures/shared/summary-instructions.json";
import { createFakeBackend, FAKE_DEFAULT_INSTRUCTIONS } from "./fakeBackend";

interface SaveCase {
  text: string | null;
  repeat?: number;
  saved?: string | null;
  tooLong?: boolean;
}

describe("the fake summary instructions commands", () => {
  it("allow the length the core allows", async () => {
    const loaded = (await createFakeBackend().handle("summary_instructions")) as SummaryInstructions;

    expect(loaded.maxChars).toBe(instructions.maxChars);
  });

  it.each(instructions.saves as SaveCase[])("save $text the way the core does", async (save) => {
    const backend = createFakeBackend();
    const times = save.repeat ?? 1;
    const text = save.text === null ? null : save.text.replace("{default}", FAKE_DEFAULT_INSTRUCTIONS).repeat(times);

    const saving = backend.handle("set_summary_instructions", { text });

    if (save.tooLong) {
      await expect(saving).rejects.toMatchObject({ kind: "invalid" });
    } else {
      const saved = save.saved === null || save.saved === undefined ? null : save.saved.repeat(times);
      expect(((await saving) as SummaryInstructions).custom).toBe(saved);
    }
  });
});
