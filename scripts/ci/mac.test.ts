// @vitest-environment node
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const script = resolve("scripts/ci/mac.ts");

const RUST_COMMANDS = [
  "cargo fmt --check",
  "cargo clippy --workspace --all-targets -- -D warnings",
  "cargo test --workspace",
  "cargo test --workspace --examples",
];
const RUST_PREPARATION = ["fetch-native.sh ", "rustup toolchain install --no-self-update", "cargo fetch --locked"];
const SCREENSHOT_COMMAND = "npm run screenshots:check";

let folder: string;
let origin: string;
let checkout: string;
let log: string;

const git = (cwd: string, ...args: string[]) =>
  execFileSync("git", ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", ...args], { cwd, encoding: "utf8" }).trim();

const write = (path: string, text: string) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};

const writeProgram = (path: string, body: string) => {
  write(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
};

const commitFiles = (cwd: string, ...paths: string[]) => {
  for (const path of paths) {
    write(join(cwd, path), `${path} ${Math.random()}`);
  }
  git(cwd, "add", ".");
  git(cwd, "commit", "--quiet", "-m", paths.join(" "));
};

const head = () => git(checkout, "rev-parse", "HEAD");

const pullRequestAt = (sha: string) => JSON.stringify([{ headRefOid: sha, author: { login: "owner" } }]);

interface Scenario {
  pullRequests?: string;
  during?: { command: string; shell: string };
}

const run = ({ pullRequests = pullRequestAt(head()), during }: Scenario = {}) =>
  spawnSync(process.execPath, [script], {
    cwd: checkout,
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${join(folder, "bin")}${delimiter}${process.env.PATH}`,
      LOG: log,
      PULL_REQUESTS: pullRequests,
      DURING_COMMAND: during?.command ?? "",
      DURING_SHELL: during?.shell ?? "",
    },
  });

const logged = () => (existsSync(log) ? readFileSync(log, "utf8").split("\n").filter(Boolean) : []);
const statuses = () => logged().filter((line) => line.startsWith("gh api"));
const checks = () => logged().filter((line) => [...RUST_COMMANDS, SCREENSHOT_COMMAND].includes(line));

const expectStatus = (sha: string, state: string) => {
  expect(statuses()).toHaveLength(1);
  expect(statuses()[0]).toContain(`repos/{owner}/{repo}/statuses/${sha}`);
  expect(statuses()[0]).toContain(`state=${state}`);
  expect(statuses()[0]).toContain("context=macOS checks");
};

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "earshot-mac-"));
  origin = join(folder, "origin");
  checkout = join(folder, "checkout");
  log = join(folder, "log");

  const recordAndAct = 'echo "$(basename "$0") $*" >> "$LOG"\nif [ "$(basename "$0") $*" = "$DURING_COMMAND" ]; then eval "$DURING_SHELL"; fi';
  writeProgram(join(folder, "bin", "npm"), `${recordAndAct}\n[ "$1" != run ] || echo "CI=$CI" >> "$LOG"`);
  writeProgram(join(folder, "bin", "npx"), recordAndAct);
  writeProgram(join(folder, "bin", "rustup"), `${recordAndAct}\n[ "$(basename "$PWD")" = src-tauri ]`);
  writeProgram(join(folder, "bin", "cargo"), `${recordAndAct}\n[ "$(basename "$PWD")" = src-tauri ]`);
  writeProgram(join(folder, "bin", "gh"), 'if [ "$1" = pr ]; then echo "$PULL_REQUESTS"; else echo "gh $*" >> "$LOG"; fi');

  git(folder, "init", "--quiet", "--initial-branch=main", origin);
  writeProgram(join(origin, "scripts", "fetch-native.sh"), recordAndAct);
  commitFiles(origin, "README.md", "src-tauri/src/lib.rs");
  git(folder, "clone", "--quiet", `file://${origin}`, checkout);
  git(checkout, "switch", "--quiet", "-c", "feature");
});

afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

describe("which checks run", () => {
  it("runs only the Rust checks for a Rust change, and sets a pass", () => {
    commitFiles(checkout, "src-tauri/src/lib.rs");
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(checks()).toEqual(RUST_COMMANDS);
    expect(logged().slice(0, 3)).toEqual(RUST_PREPARATION);
    expectStatus(head(), "success");
  });

  it("runs only the Screenshots check for a UI change, and never reuses a running server", () => {
    commitFiles(checkout, "src/App.tsx");
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(logged().slice(0, 4)).toEqual(["npm ci", "npx playwright install chromium", SCREENSHOT_COMMAND, "CI=1"]);
    expect(checks()).toEqual([SCREENSHOT_COMMAND]);
    expectStatus(head(), "success");
  });

  it("runs both for a change to both", () => {
    commitFiles(checkout, "src/App.tsx", "src-tauri/src/lib.rs");
    expect(run().status).toBe(0);
    expect(checks()).toEqual([SCREENSHOT_COMMAND, ...RUST_COMMANDS]);
    expectStatus(head(), "success");
  });

  it("runs nothing for a docs change, and sets a pass", () => {
    commitFiles(checkout, "README.md");
    expect(run().status).toBe(0);
    expect(logged()).toEqual(statuses());
    expectStatus(head(), "success");
  });

  it("ignores files that only main changed after the branch started", () => {
    commitFiles(checkout, "README.md");
    commitFiles(origin, "src-tauri/src/lib.rs");
    expect(run().status).toBe(0);
    expect(checks()).toEqual([]);
  });

  it("counts a Rust file that the branch moved away", () => {
    git(checkout, "mv", "src-tauri/src/lib.rs", "notes.txt");
    git(checkout, "commit", "--quiet", "-m", "Move");
    expect(run().status).toBe(0);
    expect(checks()).toEqual(RUST_COMMANDS);
  });
});

describe("a failed check", () => {
  for (const command of [...RUST_COMMANDS, SCREENSHOT_COMMAND]) {
    it(`sets a failure when ${command} fails`, () => {
      commitFiles(checkout, "src/App.tsx", "src-tauri/src/lib.rs");
      const result = run({ during: { command, shell: "exit 1" } });
      expect(result.status).toBe(1);
      expect(checks().at(-1)).toBe(command);
      expectStatus(head(), "failure");
    });
  }
});

describe("a result that the script can't trust", () => {
  const expectNoStatus = (result: ReturnType<typeof run>, message: string) => {
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(message);
    expect(statuses()).toEqual([]);
  };

  beforeEach(() => {
    commitFiles(checkout, "src-tauri/src/lib.rs");
  });

  it("stops first when a tracked file has uncommitted changes", () => {
    write(join(checkout, "README.md"), "changed");
    expectNoStatus(run(), "uncommitted changes");
    expect(checks()).toEqual([]);
  });

  it("stops first when there is a new file that Git does not track", () => {
    write(join(checkout, "new.txt"), "new");
    expectNoStatus(run(), "uncommitted changes");
    expect(checks()).toEqual([]);
  });

  it("stops first when the commit is not the head of an open pull request", () => {
    expectNoStatus(run({ pullRequests: pullRequestAt(git(checkout, "rev-parse", "HEAD~1")) }), "not the head of an open pull request");
    expect(checks()).toEqual([]);
  });

  it("stops first when no pull request is open", () => {
    expectNoStatus(run({ pullRequests: "[]" }), "not the head of an open pull request");
    expect(checks()).toEqual([]);
  });

  it("sets nothing when a file changes during the run", () => {
    expectNoStatus(run({ during: { command: "cargo test --workspace", shell: "echo changed > src/lib.rs" } }), "changed during the run");
  });

  it("sets nothing when the commit changes during the run", () => {
    const shell = "git -c user.name=Test -c user.email=test@example.com -c commit.gpgsign=false commit --quiet --allow-empty -m New";
    expectNoStatus(run({ during: { command: "cargo test --workspace", shell } }), "changed during the run");
  });

  it("sets nothing when a check fails after a file changed", () => {
    expectNoStatus(run({ during: { command: "cargo test --workspace", shell: "echo changed > src/lib.rs; exit 1" } }), "changed during the run");
  });

  for (const command of RUST_PREPARATION) {
    it(`sets nothing when a download fails in ${command}`, () => {
      expectNoStatus(run({ during: { command, shell: "exit 1" } }), "Could not prepare");
      expect(checks()).toEqual([]);
    });
  }

  it("sets nothing when a signal stops a check", () => {
    expectNoStatus(run({ during: { command: "cargo test --workspace", shell: "kill -TERM $$" } }), "stopped before it finished");
  });
});
