import { execFileSync, spawnSync } from "node:child_process";
import { runsCheck } from "./changes.ts";
import { readOpenPullRequests, setStatus } from "./status.ts";

interface Command {
  line: string;
  folder: string;
  env?: Record<string, string>;
}

interface MacCheck {
  prepare: Command[];
  run: Command[];
}

const SCREENSHOTS: MacCheck = {
  prepare: [
    { line: "npm ci", folder: "." },
    { line: "npx playwright install chromium", folder: "." },
  ],
  run: [{ line: "npm run screenshots:check", folder: ".", env: { CI: "1" } }],
};

const RUST: MacCheck = {
  prepare: [
    { line: "./scripts/fetch-native.sh", folder: "." },
    { line: "rustup toolchain install --no-self-update", folder: "src-tauri" },
    { line: "cargo fetch --locked", folder: "src-tauri" },
  ],
  run: [
    { line: "cargo fmt --check", folder: "src-tauri" },
    { line: "cargo clippy --workspace --all-targets -- -D warnings", folder: "src-tauri" },
    { line: "cargo test --workspace", folder: "src-tauri" },
    { line: "cargo test --workspace --examples", folder: "src-tauri" },
  ],
};

function git(args: string[]): string {
  return execFileSync("git", args, { encoding: "utf8" }).trim();
}

function readCommit(): string {
  return git(["rev-parse", "HEAD"]);
}

function hasUncommittedChanges(): boolean {
  return git(["status", "--porcelain", "--untracked-files=all"]) !== "";
}

function readChangedFiles(): string[] {
  git(["fetch", "--quiet", "origin", "main"]);
  return git(["diff", "--name-only", "--no-renames", "FETCH_HEAD...HEAD"]).split("\n").filter(Boolean);
}

function checksFor(files: string[]): MacCheck[] {
  const checks: MacCheck[] = [];
  if (runsCheck("screenshots", "pull_request", files)) {
    checks.push(SCREENSHOTS);
  }
  if (runsCheck("rust", "pull_request", files)) {
    checks.push(RUST);
  }
  return checks;
}

function passes({ line, folder, env }: Command): boolean {
  console.log(`\n> ${line}`);
  const [program, ...args] = line.split(" ");
  const result = spawnSync(program, args, { cwd: folder, env: { ...process.env, ...env }, stdio: "inherit" });
  if (result.status === null) {
    throw new Error(`"${line}" stopped before it finished, so no status is set. ${result.error?.message ?? result.signal}`);
  }
  return result.status === 0;
}

function prepare(commands: Command[]) {
  const failed = commands.find((command) => !passes(command));
  if (failed !== undefined) {
    throw new Error(`Could not prepare the checks, so no status is set. This command failed: ${failed.line}`);
  }
}

function requireTestableCommit(commit: string) {
  if (hasUncommittedChanges()) {
    throw new Error("There are uncommitted changes. Commit or remove them, then run this again.");
  }
  if (!readOpenPullRequests().some((pullRequest) => pullRequest.headRefOid === commit)) {
    throw new Error(`Commit ${commit} is not the head of an open pull request. Push it and open one, then run this again.`);
  }
}

function requireSameFiles(commit: string) {
  if (readCommit() !== commit || hasUncommittedChanges()) {
    throw new Error("The files or the commit changed during the run, so no status is set. Run this again.");
  }
}

function main() {
  const commit = readCommit();
  requireTestableCommit(commit);

  const checks = checksFor(readChangedFiles());
  prepare(checks.flatMap((check) => check.prepare));
  const failed = checks.flatMap((check) => check.run).find((command) => !passes(command));
  requireSameFiles(commit);

  if (failed !== undefined) {
    setStatus(commit, "failure", `Failed: ${failed.line}`);
    process.exitCode = 1;
    return;
  }
  setStatus(commit, "success", checks.length === 0 ? "No Rust or UI files changed" : "Passed on the owner's Mac");
}

if (import.meta.main) {
  try {
    main();
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
