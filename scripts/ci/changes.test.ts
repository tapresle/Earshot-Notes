// @vitest-environment node
import { describe, expect, it } from "vitest";
import { type Check, CHECKS, diffBase, readChecks, renderOutputs, runsCheck } from "./changes";

const filesThatRun: Record<Check, string[]> = {
  rust: ["src-tauri/src/chunker.rs", "src-tauri/Cargo.toml", "scripts/fetch-native.sh", "scripts/build-whisper.sh", ".github/workflows/rust.yml"],
  screenshots: [
    "src/App.tsx",
    "src/styles.css",
    "index.html",
    "preview.html",
    "screenshots/scenes.spec.ts",
    "docs/screenshots/meeting-light.png",
    "playwright.config.ts",
    "vite.config.ts",
    "package.json",
    "package-lock.json",
    ".github/workflows/screenshots.yml",
  ],
  frontend: [
    "src/App.tsx",
    "scripts/ci/changes.ts",
    "scripts/upstream/reviewed.json",
    "package.json",
    "package-lock.json",
    "tsconfig.json",
    "tsconfig.node.json",
    "vite.config.ts",
    ".oxlintrc.json",
    "playwright.config.ts",
    "screenshots/scenes.spec.ts",
    "index.html",
    "preview.html",
    ".github/workflows/ci.yml",
    "src-tauri/ipc-contract.json",
    "src-tauri/tests/fixtures/shared/speaker-labels.json",
    "src-tauri/Cargo.lock",
    "src-tauri/src/models/mod.rs",
    "src-tauri/src/llm/llama.rs",
  ],
  notices: [
    "package.json",
    "package-lock.json",
    "src-tauri/Cargo.toml",
    "src-tauri/crates/needle-sys/Cargo.toml",
    "src-tauri/Cargo.lock",
    "scripts/notices/about.toml",
    "scripts/generate-notices.sh",
    "src-tauri/resources/licenses/third-party-notices.txt",
    ".github/workflows/ci.yml",
  ],
  deny: ["src-tauri/Cargo.toml", "src-tauri/crates/macos-audio/Cargo.toml", "src-tauri/Cargo.lock", "src-tauri/deny.toml", ".github/workflows/ci.yml"],
};

const filesThatSkip: Record<Check, string[]> = {
  rust: ["src/App.tsx", "scripts/upstream/check.ts", "package-lock.json", ".github/workflows/ci.yml"],
  screenshots: ["src-tauri/src/lib.rs", "scripts/ci/changes.ts", "tsconfig.json", ".github/workflows/ci.yml"],
  frontend: ["src-tauri/src/chunker.rs", "src-tauri/Cargo.toml", "src-tauri/deny.toml", ".github/workflows/rust.yml"],
  notices: ["src/App.tsx", "src-tauri/src/lib.rs", "src-tauri/deny.toml", "scripts/upstream/check.ts", "src-tauri/resources/licenses/onnxruntime-LICENSE.txt"],
  deny: ["src/App.tsx", "src-tauri/src/lib.rs", "package-lock.json", "docs/examples/Cargo.toml", "scripts/notices/about.toml", "src-tauri/resources/licenses/third-party-notices.txt"],
};

const docsOnly = ["docs/decisions/log.md", "README.md", "AGENTS.md", "site/index.html", "docs/releases/v0.5.0.md"];

describe("runsCheck", () => {
  for (const check of CHECKS) {
    it(`runs ${check} for each file in its list`, () => {
      for (const file of filesThatRun[check]) {
        expect(runsCheck(check, [file]), file).toBe(true);
      }
    });

    it(`skips ${check} for files outside its list`, () => {
      for (const file of filesThatSkip[check]) {
        expect(runsCheck(check, [file]), file).toBe(false);
      }
    });

    it(`skips ${check} for a docs-only change`, () => {
      expect(runsCheck(check, docsOnly)).toBe(false);
    });
  }

  it("runs a check when any one of several files is in its list", () => {
    expect(runsCheck("rust", [...docsOnly, "src-tauri/src/lib.rs"])).toBe(true);
  });

  it("skips every check when nothing changed", () => {
    for (const check of CHECKS) {
      expect(runsCheck(check, [])).toBe(false);
    }
  });
});

describe("diffBase", () => {
  const before = "ccfa29463d804c173f50518c17eedf9bcf14e54f";

  it("compares a pull request's merge commit with its first parent", () => {
    expect(diffBase("pull_request", before)).toEqual({ kind: "diff", base: "HEAD^1", fetch: false });
  });

  it("compares a push with the commit before it", () => {
    expect(diffBase("push", before)).toEqual({ kind: "diff", base: before, fetch: true });
  });

  it("runs every check for a push without an earlier commit", () => {
    expect(diffBase("push", "0000000000000000000000000000000000000000")).toEqual({ kind: "all" });
    expect(diffBase("push", undefined)).toEqual({ kind: "all" });
    expect(diffBase("push", "")).toEqual({ kind: "all" });
  });

  it("runs every check for a manual or scheduled run", () => {
    expect(diffBase("workflow_dispatch", undefined)).toEqual({ kind: "all" });
    expect(diffBase("schedule", undefined)).toEqual({ kind: "all" });
  });
});

describe("renderOutputs", () => {
  it("writes one line for each check", () => {
    expect(renderOutputs(["frontend", "deny"], ["src/App.tsx"])).toBe("frontend=true\ndeny=false\n");
  });

  it("runs every check when the changes are all", () => {
    expect(renderOutputs(["rust"], "all")).toBe("rust=true\n");
  });
});

describe("readChecks", () => {
  it("accepts known check names", () => {
    expect(readChecks(["frontend", "notices", "deny"])).toEqual(["frontend", "notices", "deny"]);
  });

  it("refuses an unknown or missing check name", () => {
    expect(() => readChecks(["rusty"])).toThrow('Unknown check "rusty"');
    expect(() => readChecks([])).toThrow("Name at least one check");
  });
});
