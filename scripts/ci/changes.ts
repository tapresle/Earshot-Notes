import { execFileSync } from "node:child_process";

export const CHECKS = ["rust", "screenshots", "frontend", "notices", "deny", "summarize", "voices", "whisper", "whistle"] as const;

export type Check = (typeof CHECKS)[number];

export type ComparedEvent = "pull_request" | "push";

export type Base = { kind: "all" } | { kind: "diff"; event: ComparedEvent; base: string; fetch: boolean };

export type Changes = { kind: "all" } | { kind: "files"; event: ComparedEvent; files: string[] };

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

const rustModule =
  (name: string): Matches =>
  (path) =>
    path === `src-tauri/src/${name}.rs` || path.startsWith(`src-tauri/src/${name}/`);

const speechFixture: Matches = (path) => path.startsWith("src-tauri/tests/fixtures/speech-");
const voicesFixture: Matches = (path) => path.startsWith("src-tauri/tests/fixtures/speakers-");

const packageLock = file("package-lock.json");
const npmManifests = [file("package.json"), packageLock];
const cargoLock = file("src-tauri/Cargo.lock");
const nativeScripts = [file("scripts/fetch-native.sh"), file("scripts/build-whisper.sh")];
const ciWorkflow = file(".github/workflows/ci.yml");
const rustWorkflow = file(".github/workflows/rust.yml");
const screenshotsWorkflow = file(".github/workflows/screenshots.yml");

const sharedRustInputs = [
  cargoLock,
  file("src-tauri/rust-toolchain.toml"),
  file("src-tauri/.cargo/config.toml"),
  folder("src-tauri/crates/whisper-sys/native/"),
  ...nativeScripts,
  rustWorkflow,
];

const storeAndWhatItUses = [
  rustModule("store"),
  rustModule("vault/key"),
  folder("src-tauri/migrations/"),
  rustModule("marks"),
  rustModule("vocabulary"),
  rustModule("transcribe/echo"),
];

const everyModelTest = [
  ...sharedRustInputs,
  ...storeAndWhatItUses,
  cargoManifest,
  file("src-tauri/build.rs"),
  folder("src-tauri/crates/needle-sys/"),
  folder("src-tauri/crates/whisper-sys/"),
  file("scripts/ci/changes.ts"),
];

const RUN_WHEN_CHANGED: Record<Check, Matches[]> = {
  rust: [folder("src-tauri/"), ...nativeScripts, rustWorkflow],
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
    screenshotsWorkflow,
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
    rustWorkflow,
    screenshotsWorkflow,
    file(".github/workflows/macos-checks.yml"),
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
  summarize: [...everyModelTest, file("src-tauri/tests/summarize.rs"), rustModule("llm"), rustModule("summarize")],
  voices: [...everyModelTest, file("src-tauri/tests/voices.rs"), voicesFixture, rustModule("voices"), rustModule("transcribe/whistle")],
  whisper: [
    ...everyModelTest,
    file("src-tauri/tests/whisper.rs"),
    speechFixture,
    rustModule("chunker"),
    rustModule("llm"),
    rustModule("transcribe"),
  ],
  whistle: [
    ...everyModelTest,
    file("src-tauri/tests/whistle.rs"),
    speechFixture,
    rustModule("audio"),
    rustModule("chunker"),
    rustModule("recording"),
    rustModule("recordings"),
    rustModule("transcribe"),
    folder("src-tauri/crates/macos-audio/"),
  ],
};

const RUN_WHEN_PUSHED: Partial<Record<Check, Matches[]>> = {
  rust: sharedRustInputs,
  screenshots: [packageLock, screenshotsWorkflow],
};

const NO_EARLIER_COMMIT = /^0*$/;

function filesThatRun(check: Check, event: ComparedEvent): Matches[] {
  const pushList = event === "push" ? RUN_WHEN_PUSHED[check] : undefined;
  return pushList ?? RUN_WHEN_CHANGED[check];
}

export function runsCheck(check: Check, event: ComparedEvent, changedFiles: string[]): boolean {
  const patterns = filesThatRun(check, event);
  return changedFiles.some((path) => patterns.some((matches) => matches(path)));
}

export function diffBase(event: string, before: string | undefined): Base {
  if (event === "pull_request") {
    return { kind: "diff", event, base: "HEAD^1", fetch: false };
  }
  if (event === "push" && before !== undefined && !NO_EARLIER_COMMIT.test(before)) {
    return { kind: "diff", event, base: before, fetch: true };
  }
  return { kind: "all" };
}

export function renderOutputs(checks: Check[], changes: Changes): string {
  return checks.map((check) => `${check}=${changes.kind === "all" || runsCheck(check, changes.event, changes.files)}\n`).join("");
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

function readChanges(base: Base): Changes {
  if (base.kind === "all") {
    return base;
  }
  if (base.fetch) {
    git(["fetch", "--no-tags", "--depth=1", "origin", base.base]);
  }
  const files = git(["diff", "--name-only", "--no-renames", base.base, "HEAD"]).split("\n").filter(Boolean);
  return { kind: "files", event: base.event, files };
}

function main() {
  const checks = readChecks(process.argv.slice(2));
  const changes = readChanges(diffBase(process.env.EVENT ?? "", process.env.BEFORE));
  process.stdout.write(renderOutputs(checks, changes));
}

if (import.meta.main) {
  main();
}
