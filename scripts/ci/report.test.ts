// @vitest-environment node
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { isFromSomeoneElse, type Run, stateOf } from "./report";

const COMMIT = "ccfa29463d804c173f50518c17eedf9bcf14e54f";
const OTHER_COMMIT = "1111111111111111111111111111111111111111";
const OWNER = "owner";

const passed: Run = { status: "completed", conclusion: "success" };
const failed: Run = { status: "completed", conclusion: "failure" };
const running: Run = { status: "in_progress", conclusion: null };
const waitingForApproval: Run = { status: "completed", conclusion: "action_required" };

const pullRequest = (login: string, headRefOid = COMMIT) => ({ headRefOid, author: { login } });

describe("isFromSomeoneElse", () => {
  it("is true for a commit at the head of a pull request from Dependabot or another person", () => {
    expect(isFromSomeoneElse([pullRequest("app/dependabot")], COMMIT, OWNER)).toBe(true);
    expect(isFromSomeoneElse([pullRequest(OWNER, OTHER_COMMIT), pullRequest("contributor")], COMMIT, OWNER)).toBe(true);
  });

  it("is false for a pull request from the owner, whose macOS jobs were skipped", () => {
    expect(isFromSomeoneElse([pullRequest(OWNER)], COMMIT, OWNER)).toBe(false);
  });

  it("is false when the owner and someone else both have a pull request at the commit", () => {
    expect(isFromSomeoneElse([pullRequest("contributor"), pullRequest(OWNER)], COMMIT, OWNER)).toBe(false);
  });

  it("is false when no open pull request has the commit at its head", () => {
    expect(isFromSomeoneElse([], COMMIT, OWNER)).toBe(false);
    expect(isFromSomeoneElse([pullRequest("contributor", OTHER_COMMIT)], COMMIT, OWNER)).toBe(false);
  });
});

describe("stateOf", () => {
  it("is a success only when both runs passed", () => {
    expect(stateOf([passed, passed])).toBe("success");
  });

  it("is a failure when both runs finished and one did not pass", () => {
    expect(stateOf([passed, failed])).toBe("failure");
    expect(stateOf([failed, passed])).toBe("failure");
    expect(stateOf([passed, { status: "completed", conclusion: "cancelled" }])).toBe("failure");
  });

  it("is unknown while a run is missing, still runs, or waits for approval", () => {
    expect(stateOf([passed, undefined])).toBeUndefined();
    expect(stateOf([passed, running])).toBeUndefined();
    expect(stateOf([failed, running])).toBeUndefined();
    expect(stateOf([passed, waitingForApproval])).toBeUndefined();
  });
});

describe("the script", () => {
  let folder: string;
  let log: string;

  const run = ({ login = "app/dependabot", rust = passed, screenshots = passed, commit = COMMIT } = {}) =>
    spawnSync(process.execPath, [resolve("scripts/ci/report.ts"), commit, OWNER], {
      cwd: folder,
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: `${folder}${delimiter}${process.env.PATH}`,
        LOG: log,
        PULL_REQUESTS: JSON.stringify([pullRequest(login)]),
        RUST: JSON.stringify({ workflow_runs: [rust] }),
        SCREENSHOTS: JSON.stringify({ workflow_runs: [screenshots] }),
      },
    });

  const calls = () => (existsSync(log) ? readFileSync(log, "utf8") : "");

  beforeEach(() => {
    folder = mkdtempSync(join(tmpdir(), "earshot-report-"));
    log = join(folder, "log");
    const gh = join(folder, "gh");
    writeFileSync(
      gh,
      `#!/bin/sh
echo "$*" >> "$LOG"
case "$*" in
  "pr list"*) echo "$PULL_REQUESTS" ;;
  *workflows/rust.yml/runs*"head_sha=${COMMIT}"*) echo "$RUST" ;;
  *workflows/screenshots.yml/runs*"head_sha=${COMMIT}"*) echo "$SCREENSHOTS" ;;
esac
`,
    );
    chmodSync(gh, 0o755);
  });

  afterEach(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it("sets a pass on the commit when both runs passed", () => {
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(calls()).toContain(`statuses/${COMMIT} -f state=success -f context=macOS checks`);
  });

  it("reads only the runs of pull requests", () => {
    run();
    expect(calls().match(/event=pull_request/g)).toHaveLength(2);
  });

  it("sets a failure when one run failed", () => {
    run({ screenshots: failed });
    expect(calls()).toContain(`statuses/${COMMIT} -f state=failure`);
  });

  it("sets nothing for the owner's pull request, or while a run is not finished", () => {
    expect(run({ login: OWNER }).status).toBe(0);
    expect(run({ rust: running }).status).toBe(0);
    expect(calls()).not.toContain("statuses/");
  });

  it("refuses a missing owner, which would match no author", () => {
    const result = spawnSync(process.execPath, [resolve("scripts/ci/report.ts"), COMMIT, ""], { encoding: "utf8" });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("Expected the login of the repository owner");
  });

  it("refuses a commit that is not a full SHA", () => {
    const result = run({ commit: "main" });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("Expected a full commit SHA");
    expect(calls()).toBe("");
  });
});
