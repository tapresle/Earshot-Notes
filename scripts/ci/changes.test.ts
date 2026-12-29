// @vitest-environment node
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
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
    ".github/workflows/rust.yml",
    ".github/workflows/screenshots.yml",
    ".github/workflows/macos-checks.yml",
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
  summarize: ["src-tauri/tests/summarize.rs", "src-tauri/src/llm/llama.rs", "src-tauri/src/llm/template.rs", "src-tauri/src/summarize/run.rs", "src-tauri/src/summarize/prompt.rs"],
  voices: [
    "src-tauri/tests/voices.rs",
    "src-tauri/src/voices/mod.rs",
    "src-tauri/src/voices/embed.rs",
    "src-tauri/src/transcribe/whistle.rs",
    "src-tauri/tests/fixtures/speakers-4-voices.wav",
    "src-tauri/tests/fixtures/speakers-4-voices.json",
  ],
  whisper: [
    "src-tauri/tests/whisper.rs",
    "src-tauri/src/chunker.rs",
    "src-tauri/src/llm/llama.rs",
    "src-tauri/src/transcribe/whisper.rs",
    "src-tauri/src/transcribe/whistle.rs",
    "src-tauri/src/transcribe/phantom.rs",
    "src-tauri/tests/fixtures/speech-en.wav",
  ],
  whistle: [
    "src-tauri/tests/whistle.rs",
    "src-tauri/src/audio/resample.rs",
    "src-tauri/src/chunker.rs",
    "src-tauri/src/recording.rs",
    "src-tauri/src/recording/pipeline.rs",
    "src-tauri/src/recordings.rs",
    "src-tauri/src/transcribe/worker.rs",
    "src-tauri/src/transcribe/whisper.rs",
    "src-tauri/crates/macos-audio/src/tap.rs",
    "src-tauri/tests/fixtures/speech-en.wav",
    "src-tauri/tests/fixtures/speech-es.wav",
    "src-tauri/tests/fixtures/speech-vocabulary.wav",
    "src-tauri/tests/fixtures/speech-fillers.wav",
    "src-tauri/tests/fixtures/speech-only-fillers.wav",
  ],
};

const filesThatSkip: Record<Check, string[]> = {
  rust: ["src/App.tsx", "scripts/upstream/check.ts", "package-lock.json", ".github/workflows/ci.yml"],
  screenshots: ["src-tauri/src/lib.rs", "scripts/ci/changes.ts", "tsconfig.json", ".github/workflows/ci.yml"],
  frontend: ["src-tauri/src/chunker.rs", "src-tauri/Cargo.toml", "src-tauri/deny.toml", ".github/workflows/upstream.yml"],
  notices: ["src/App.tsx", "src-tauri/src/lib.rs", "src-tauri/deny.toml", "scripts/upstream/check.ts", "src-tauri/resources/licenses/onnxruntime-LICENSE.txt"],
  deny: ["src/App.tsx", "src-tauri/src/lib.rs", "package-lock.json", "docs/examples/Cargo.toml", "scripts/notices/about.toml", "src-tauri/resources/licenses/third-party-notices.txt"],
  summarize: ["src-tauri/src/voices/mod.rs", "src-tauri/src/transcribe/worker.rs", "src-tauri/src/recording.rs", "src-tauri/tests/voices.rs", "src-tauri/tests/fixtures/speech-en.wav"],
  voices: ["src-tauri/src/llm/llama.rs", "src-tauri/src/transcribe/worker.rs", "src-tauri/src/recording.rs", "src-tauri/tests/whistle.rs", "src-tauri/tests/fixtures/speech-en.wav"],
  whisper: ["src-tauri/src/recording.rs", "src-tauri/src/voices/mod.rs", "src-tauri/src/summarize/run.rs", "src-tauri/tests/fixtures/speakers-4-voices.wav"],
  whistle: ["src-tauri/src/llm/llama.rs", "src-tauri/src/summarize/run.rs", "src-tauri/src/voices/mod.rs", "src-tauri/tests/fixtures/speakers-4-voices.wav"],
};

const modelTests = ["summarize", "voices", "whisper", "whistle"] as const;

const filesThatRunEveryModelTest = [
  "src-tauri/src/store/mod.rs",
  "src-tauri/src/store/transcribed.rs",
  "src-tauri/migrations/0014_marks.sql",
  "src-tauri/src/marks.rs",
  "src-tauri/src/vocabulary.rs",
  "src-tauri/src/transcribe/echo.rs",
  "src-tauri/Cargo.toml",
  "src-tauri/Cargo.lock",
  "src-tauri/build.rs",
  "src-tauri/rust-toolchain.toml",
  "src-tauri/.cargo/config.toml",
  "src-tauri/crates/needle-sys/build.rs",
  "src-tauri/crates/whisper-sys/src/lib.rs",
  "scripts/fetch-native.sh",
  "scripts/build-whisper.sh",
  "scripts/ci/changes.ts",
  ".github/workflows/rust.yml",
];

const rustFilesThatRunNoModelTest = [
  "src-tauri/src/lib.rs",
  "src-tauri/src/tray.rs",
  "src-tauri/src/export.rs",
  "src-tauri/src/marksman.rs",
  "src-tauri/src/chat/answer.rs",
  "src-tauri/src/commands/meetings.rs",
  "src-tauri/src/models/mod.rs",
  "src-tauri/src/overlay/window.rs",
  "src-tauri/src/speakers/zoom.rs",
  "src-tauri/tests/gguf_context.rs",
  "src-tauri/tests/mcp.rs",
  "src-tauri/tests/fixtures/shared/speaker-labels.json",
  "src-tauri/tauri.conf.json",
];

const macosChecks = ["rust", "screenshots"] as const;
const linuxChecks = ["frontend", "notices", "deny"] as const;

const filesThatRunOnPush: Record<(typeof macosChecks)[number], string[]> = {
  rust: [
    "src-tauri/Cargo.lock",
    "src-tauri/rust-toolchain.toml",
    "src-tauri/.cargo/config.toml",
    "src-tauri/crates/whisper-sys/native/earshot_whisper.h",
    "src-tauri/crates/whisper-sys/native/earshot_whisper.c",
    "scripts/fetch-native.sh",
    "scripts/build-whisper.sh",
    ".github/workflows/rust.yml",
  ],
  screenshots: ["package-lock.json", ".github/workflows/screenshots.yml"],
};

const filesThatRunOnlyOnPullRequest: Record<(typeof macosChecks)[number], string[]> = {
  rust: [
    "src-tauri/src/chunker.rs",
    "src-tauri/Cargo.toml",
    "src-tauri/crates/whisper-sys/src/lib.rs",
    "src-tauri/tests/summarize.rs",
    "src-tauri/tauri.conf.json",
  ],
  screenshots: ["src/App.tsx", "src/styles.css", "screenshots/scenes.spec.ts", "docs/screenshots/meeting-light.png", "package.json"],
};

const docsOnly = ["docs/decisions/log.md", "README.md", "AGENTS.md", "site/index.html", "docs/releases/v0.5.0.md"];

describe("runsCheck", () => {
  for (const check of CHECKS) {
    it(`runs ${check} for each file in its list`, () => {
      for (const file of filesThatRun[check]) {
        expect(runsCheck(check, "pull_request", [file]), file).toBe(true);
      }
    });

    it(`skips ${check} for files outside its list`, () => {
      for (const file of filesThatSkip[check]) {
        expect(runsCheck(check, "pull_request", [file]), file).toBe(false);
      }
    });

    it(`skips ${check} for a docs-only change`, () => {
      expect(runsCheck(check, "pull_request", docsOnly)).toBe(false);
    });
  }

  it("runs a check when any one of several files is in its list", () => {
    expect(runsCheck("rust", "pull_request", [...docsOnly, "src-tauri/src/lib.rs"])).toBe(true);
  });

  it("skips every check when nothing changed", () => {
    for (const check of CHECKS) {
      expect(runsCheck(check, "pull_request", [])).toBe(false);
    }
  });
});

describe("runsCheck for a push to main", () => {
  for (const check of macosChecks) {
    it(`runs ${check} for each file that its caches or its workflow depend on`, () => {
      for (const file of filesThatRunOnPush[check]) {
        expect(runsCheck(check, "push", [file]), file).toBe(true);
      }
    });

    it(`skips ${check} for app code`, () => {
      for (const file of filesThatRunOnlyOnPullRequest[check]) {
        expect(runsCheck(check, "push", [file]), file).toBe(false);
      }
    });

    it(`runs ${check} for the same files on a pull request`, () => {
      for (const file of [...filesThatRunOnPush[check], ...filesThatRunOnlyOnPullRequest[check]]) {
        expect(runsCheck(check, "pull_request", [file]), file).toBe(true);
      }
    });

    it(`runs ${check} when app code and a cache input change together`, () => {
      expect(runsCheck(check, "push", [...filesThatRunOnlyOnPullRequest[check], filesThatRunOnPush[check][0]])).toBe(true);
    });
  }

  for (const check of linuxChecks) {
    it(`uses the pull request list for ${check}`, () => {
      for (const file of filesThatRun[check]) {
        expect(runsCheck(check, "push", [file]), file).toBe(true);
      }
      for (const file of filesThatSkip[check]) {
        expect(runsCheck(check, "push", [file]), file).toBe(false);
      }
    });
  }
});

describe("runsCheck for the model tests", () => {
  for (const test of modelTests) {
    it(`runs ${test} for each file that every model test depends on`, () => {
      for (const file of filesThatRunEveryModelTest) {
        expect(runsCheck(test, "pull_request", [file]), file).toBe(true);
      }
    });

    it(`skips ${test} for Rust code that no model test uses, while the Rust check runs`, () => {
      expect(runsCheck(test, "pull_request", rustFilesThatRunNoModelTest)).toBe(false);
      expect(runsCheck("rust", "pull_request", rustFilesThatRunNoModelTest)).toBe(true);
    });

    it(`runs ${test} for every push that runs the Rust check`, () => {
      for (const file of filesThatRunOnPush.rust) {
        expect(runsCheck(test, "push", [file]), file).toBe(true);
      }
    });
  }
});

describe("diffBase", () => {
  const before = "ccfa29463d804c173f50518c17eedf9bcf14e54f";

  it("compares a pull request's merge commit with its first parent", () => {
    expect(diffBase("pull_request", before)).toEqual({ kind: "diff", event: "pull_request", base: "HEAD^1", fetch: false });
  });

  it("compares a push with the commit before it", () => {
    expect(diffBase("push", before)).toEqual({ kind: "diff", event: "push", base: before, fetch: true });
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
    expect(renderOutputs(["frontend", "deny"], { kind: "files", event: "push", files: ["src/App.tsx"] })).toBe("frontend=true\ndeny=false\n");
  });

  it("runs every check when the changes are all", () => {
    expect(renderOutputs(["rust"], { kind: "all" })).toBe("rust=true\n");
  });
});

describe("the script", () => {
  const script = resolve("scripts/ci/changes.ts");
  let folder: string;
  let origin: string;
  let checkout: string;

  const git = (cwd: string, ...args: string[]) =>
    execFileSync("git", ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", ...args], { cwd, encoding: "utf8" }).trim();

  const commitFile = (cwd: string, path: string) => {
    mkdirSync(dirname(join(cwd, path)), { recursive: true });
    writeFileSync(join(cwd, path), path);
    git(cwd, "add", ".");
    git(cwd, "commit", "--quiet", "-m", path);
  };

  const run = (event: string, before: string, ...checks: string[]) =>
    spawnSync(process.execPath, [script, ...checks], { cwd: checkout, encoding: "utf8", env: { ...process.env, EVENT: event, BEFORE: before } });

  beforeEach(() => {
    folder = mkdtempSync(join(tmpdir(), "earshot-changes-"));
    origin = join(folder, "origin");
    checkout = join(folder, "checkout");
    git(folder, "init", "--quiet", origin);
    commitFile(origin, "README.md");
    commitFile(origin, "src-tauri/src/lib.rs");
    commitFile(origin, "src-tauri/src/chunker.rs");
    git(folder, "clone", "--quiet", "--depth=2", `file://${origin}`, checkout);
  });

  afterEach(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it("fetches the commit before a push of several commits, and skips the Rust check for app code", () => {
    const result = run("push", git(origin, "rev-parse", "HEAD~2"), "rust");
    expect(result.stdout).toBe("rust=false\n");
    expect(result.status).toBe(0);
  });

  it("runs the Rust check when a pull request changes app code", () => {
    expect(run("pull_request", "", "rust").stdout).toBe("rust=true\n");
  });

  it("runs both macOS checks on a schedule and from Run workflow", () => {
    for (const event of ["schedule", "workflow_dispatch"]) {
      expect(run(event, "", "rust", "screenshots").stdout, event).toBe("rust=true\nscreenshots=true\n");
    }
  });

  it("runs only the model tests that a pull request needs", () => {
    expect(run("pull_request", "", "rust", ...modelTests).stdout).toBe("rust=true\nsummarize=false\nvoices=false\nwhisper=true\nwhistle=true\n");
  });

  it("runs every model test on a schedule and from Run workflow", () => {
    for (const event of ["schedule", "workflow_dispatch"]) {
      expect(run(event, "", ...modelTests).stdout, event).toBe("summarize=true\nvoices=true\nwhisper=true\nwhistle=true\n");
    }
  });

  it("fails and writes no output when it cannot fetch the commit before a push", () => {
    const result = run("push", "1234567890123456789012345678901234567890", "rust");
    expect(result.status).not.toBe(0);
    expect(result.stdout).toBe("");
  });

  it("fails and writes no output when a pull request has no base to compare with", () => {
    git(checkout, "checkout", "--quiet", "--detach", "HEAD^1");
    const result = run("pull_request", "", "rust");
    expect(result.status).not.toBe(0);
    expect(result.stdout).toBe("");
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
