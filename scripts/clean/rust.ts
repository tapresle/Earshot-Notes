import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";

export const DEBUG_LIMIT_BYTES = 20 * 1000 ** 3;

export interface CleanPlan {
  kind: "clean" | "keep";
  message: string;
}

export interface CleanCommand {
  file: string;
  args: string[];
  cwd: string;
}

export function debugFolder(root: string): string {
  return join(root, "src-tauri", "target", "debug");
}

export function cleanCommand(root: string): CleanCommand {
  const crate = join(root, "src-tauri");
  return { file: "cargo", args: ["clean", "--profile", "dev", "--target-dir", join(crate, "target")], cwd: crate };
}

function gigabytes(bytes: number): string {
  return `${(bytes / 1000 ** 3).toFixed(2)} GB`;
}

export function planClean(debugBytes: number | undefined): CleanPlan {
  const limit = gigabytes(DEBUG_LIMIT_BYTES);
  if (debugBytes === undefined) {
    return { kind: "keep", message: "No debug build in src-tauri/target/debug. Nothing to delete." };
  }
  if (!Number.isFinite(debugBytes)) {
    return { kind: "keep", message: "Could not read the size of src-tauri/target/debug. Nothing to delete." };
  }
  const measured = `src-tauri/target/debug is ${gigabytes(debugBytes)}`;
  if (debugBytes <= DEBUG_LIMIT_BYTES) {
    return { kind: "keep", message: `${measured}, which is not over the ${limit} limit. Nothing to delete.` };
  }
  return { kind: "clean", message: `${measured}, which is over the ${limit} limit. Running cargo clean --profile dev.` };
}

function measureBytes(folder: string): number | undefined {
  if (!existsSync(folder)) {
    return undefined;
  }
  const kilobytes = execFileSync("du", ["-sk", folder], { encoding: "utf8" }).split("\t")[0];
  return Number(kilobytes) * 1024;
}

function main() {
  const root = join(import.meta.dirname, "..", "..");
  const plan = planClean(measureBytes(debugFolder(root)));
  console.log(plan.message);
  if (plan.kind === "clean") {
    const command = cleanCommand(root);
    execFileSync(command.file, command.args, { cwd: command.cwd, stdio: "inherit" });
  }
}

if (import.meta.main) {
  main();
}
