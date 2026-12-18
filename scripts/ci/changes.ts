import { execFileSync } from "node:child_process";

export const CHECKS = ["rust", "screenshots", "frontend", "notices", "deny"] as const;

export type Check = (typeof CHECKS)[number];

export type Base = { kind: "all" } | { kind: "diff"; base: string; fetch: boolean };

type Matches = (path: string) => boolean;

const folder =
  (prefix: string): Matches =>
  (path) =>
    path.startsWith(prefix);

const file =
  (name: string): Matches =>
  (path) =>
    path === name;

const cargoManifest: Matches = (path) => path.startsWith("src-tauri/") && path.endsWith("/Cargo.toml");

const npmManifests = [file("package.json"), file("package-lock.json")];
const cargoLock = file("src-tauri/Cargo.lock");
const ciWorkflow = file(".github/workflows/ci.yml");

const RUN_WHEN_CHANGED: Record<Check, Matches[]> = {
  rust: [folder("src-tauri/"), file("scripts/fetch-native.sh"), file("scripts/build-whisper.sh"), file(".github/workflows/rust.yml")],
  screenshots: [
    folder("src/"),
    file("index.html"),
    file("overlay.html"),
    file("preview.html"),
    folder("screenshots/"),
    folder("docs/screenshots/"),
    file("playwright.config.ts"),
    file("vite.config.ts"),
    ...npmManifests,
    file(".github/workflows/screenshots.yml"),
  ],
  frontend: [
    folder("src/"),
    folder("scripts/"),
    ...npmManifests,
    file("tsconfig.json"),
    file("tsconfig.node.json"),
    file("vite.config.ts"),
    file(".oxlintrc.json"),
    file("playwright.config.ts"),
    folder("screenshots/"),
    file("index.html"),
    file("overlay.html"),
    file("preview.html"),
    ciWorkflow,
    file("src-tauri/ipc-contract.json"),
    folder("src-tauri/tests/fixtures/shared/"),
    cargoLock,
    file("src-tauri/src/models/mod.rs"),
    file("src-tauri/src/llm/llama.rs"),
  ],
  notices: [
    ...npmManifests,
    cargoManifest,
    cargoLock,
    folder("scripts/notices/"),
    file("scripts/generate-notices.sh"),
    file("src-tauri/resources/licenses/third-party-notices.txt"),
    ciWorkflow,
  ],
  deny: [cargoManifest, cargoLock, file("src-tauri/deny.toml"), ciWorkflow],
};

const NO_EARLIER_COMMIT = /^0*$/;

export function runsCheck(check: Check, changedFiles: string[]): boolean {
  const patterns = RUN_WHEN_CHANGED[check];
  return changedFiles.some((path) => patterns.some((matches) => matches(path)));
}

export function diffBase(event: string, before: string | undefined): Base {
  if (event === "pull_request") {
    return { kind: "diff", base: "HEAD^1", fetch: false };
  }
  if (event === "push" && before !== undefined && !NO_EARLIER_COMMIT.test(before)) {
    return { kind: "diff", base: before, fetch: true };
  }
  return { kind: "all" };
}

export function renderOutputs(checks: Check[], changes: string[] | "all"): string {
  return checks.map((check) => `${check}=${changes === "all" || runsCheck(check, changes)}\n`).join("");
}

export function readChecks(args: string[]): Check[] {
  if (args.length === 0) {
    throw new Error(`Name at least one check: ${CHECKS.join(", ")}.`);
  }
  return args.map((name) => {
    const check = CHECKS.find((known) => known === name);
    if (check === undefined) {
      throw new Error(`Unknown check "${name}". Known checks: ${CHECKS.join(", ")}.`);
    }
    return check;
  });
}

function git(args: string[]): string {
  return execFileSync("git", args, { encoding: "utf8" });
}

function readChangedFiles(base: Base): string[] | "all" {
  if (base.kind === "all") {
    return "all";
  }
  if (base.fetch) {
    git(["fetch", "--no-tags", "--depth=1", "origin", base.base]);
  }
  return git(["diff", "--name-only", "--no-renames", base.base, "HEAD"]).split("\n").filter(Boolean);
}

function main() {
  const checks = readChecks(process.argv.slice(2));
  const changes = readChangedFiles(diffBase(process.env.EVENT ?? "", process.env.BEFORE));
  process.stdout.write(renderOutputs(checks, changes));
}

if (import.meta.main) {
  main();
}
