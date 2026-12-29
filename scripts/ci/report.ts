import { gh, type PullRequest, readOpenPullRequests, setStatus, type State } from "./status.ts";

const MACOS_WORKFLOWS = ["rust.yml", "screenshots.yml"];

export interface Run {
  status: string;
  conclusion: string | null;
}

export function isFromSomeoneElse(openPullRequests: PullRequest[], commit: string, owner: string): boolean {
  const atCommit = openPullRequests.filter((pullRequest) => pullRequest.headRefOid === commit);
  return atCommit.length > 0 && atCommit.every((pullRequest) => pullRequest.author.login !== owner);
}

function isFinished(run: Run | undefined): run is Run {
  return run !== undefined && run.status === "completed" && run.conclusion !== "action_required";
}

export function stateOf(runs: (Run | undefined)[]): State | undefined {
  if (!runs.every(isFinished)) {
    return undefined;
  }
  return runs.every((run) => run.conclusion === "success") ? "success" : "failure";
}

function readCommit(argument: string | undefined): string {
  if (argument === undefined || !/^[0-9a-f]{40}$/.test(argument)) {
    throw new Error(`Expected a full commit SHA, got ${JSON.stringify(argument)}.`);
  }
  return argument;
}

function readOwner(argument: string | undefined): string {
  if (!argument) {
    throw new Error("Expected the login of the repository owner.");
  }
  return argument;
}

function readLatestRun(workflow: string, commit: string): Run | undefined {
  const query = `head_sha=${commit}&event=pull_request&per_page=1`;
  const response = JSON.parse(gh(["api", `repos/{owner}/{repo}/actions/workflows/${workflow}/runs?${query}`])) as { workflow_runs: Run[] };
  return response.workflow_runs[0];
}

function main() {
  const commit = readCommit(process.argv[2]);
  const owner = readOwner(process.argv[3]);

  if (!isFromSomeoneElse(readOpenPullRequests(), commit, owner)) {
    console.log(`No open pull request from someone else has ${commit} at its head. No status is set.`);
    return;
  }
  const state = stateOf(MACOS_WORKFLOWS.map((workflow) => readLatestRun(workflow, commit)));
  if (state === undefined) {
    console.log(`The Rust and Screenshots runs of ${commit} are not both finished. No status is set.`);
    return;
  }
  setStatus(commit, state, state === "success" ? "Rust and Screenshots passed on GitHub" : "Rust or Screenshots failed on GitHub");
}

if (import.meta.main) {
  main();
}
