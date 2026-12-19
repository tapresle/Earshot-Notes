// @vitest-environment node
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { DEBUG_LIMIT_BYTES, debugFolder, planClean } from "./rust";

describe("planClean", () => {
  it("cleans when the debug build is over the limit", () => {
    const plan = planClean(61_000_000_000);
    expect(plan.kind).toBe("clean");
    expect(plan.message).toContain("61.0 GB");
    expect(plan.message).toContain("cargo clean --profile dev");
  });

  it("cleans a debug build one byte over the limit", () => {
    expect(planClean(DEBUG_LIMIT_BYTES + 1).kind).toBe("clean");
  });

  it("keeps a debug build that is exactly at the limit", () => {
    const plan = planClean(DEBUG_LIMIT_BYTES);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("Nothing to delete");
  });

  it("keeps a debug build that is under the limit", () => {
    const plan = planClean(4_800_000_000);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("4.8 GB");
  });

  it("keeps everything when there is no debug build", () => {
    const plan = planClean(undefined);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("No debug build");
  });
});

describe("debugFolder", () => {
  it("is the debug build of the checkout it is given", () => {
    const worktree = join("/", "Users", "dev", "Earshot-363");
    expect(debugFolder(worktree)).toBe(join(worktree, "src-tauri", "target", "debug"));
  });
});
