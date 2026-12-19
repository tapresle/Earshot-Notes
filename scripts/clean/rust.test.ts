// @vitest-environment node
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { cleanCommand, DEBUG_LIMIT_BYTES, debugFolder, planClean } from "./rust";

describe("planClean", () => {
  it("cleans when the debug build is over the limit", () => {
    const plan = planClean(61_000_000_000);
    expect(plan.kind).toBe("clean");
    expect(plan.message).toContain("61.00 GB");
    expect(plan.message).toContain("cargo clean --profile dev");
  });

  it("cleans a debug build one byte over the limit", () => {
    expect(planClean(DEBUG_LIMIT_BYTES + 1).kind).toBe("clean");
  });

  it("shows the difference for a debug build just over the limit", () => {
    expect(planClean(20_040_000_000).message).toContain("20.04 GB");
  });

  it("keeps a debug build that is exactly at the limit", () => {
    const plan = planClean(DEBUG_LIMIT_BYTES);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("Nothing to delete");
  });

  it("keeps a debug build that is under the limit", () => {
    const plan = planClean(4_800_000_000);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("4.80 GB");
  });

  it("keeps everything when there is no debug build", () => {
    const plan = planClean(undefined);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("No debug build");
  });

  it("keeps everything when the size could not be read", () => {
    const plan = planClean(Number.NaN);
    expect(plan.kind).toBe("keep");
    expect(plan.message).toContain("Could not read the size");
  });
});

const worktree = join("/", "Users", "dev", "Earshot-363");
const mainCheckout = join("/", "Users", "dev", "Earshot");

describe("debugFolder", () => {
  it("is the debug build of the checkout it is given", () => {
    expect(debugFolder(worktree)).toBe(join(worktree, "src-tauri", "target", "debug"));
  });
});

describe("cleanCommand", () => {
  it("cleans only the dev profile of the given checkout's target folder", () => {
    expect(cleanCommand(worktree)).toEqual({
      file: "cargo",
      args: ["clean", "--profile", "dev", "--target-dir", join(worktree, "src-tauri", "target")],
      cwd: join(worktree, "src-tauri"),
    });
  });

  it("never names the release profile", () => {
    expect(cleanCommand(worktree).args).not.toContain("release");
  });

  it("never points a worktree at the main checkout", () => {
    const command = cleanCommand(worktree);
    expect(command.cwd.startsWith(mainCheckout + "/")).toBe(false);
    expect(command.args.some((argument) => argument.startsWith(mainCheckout + "/"))).toBe(false);
  });
});
