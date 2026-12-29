import { execFileSync } from "node:child_process";

export const STATUS_NAME = "macOS checks";

export type State = "success" | "failure";

export interface PullRequest {
  headRefOid: string;
  author: { login: string };
}

export function gh(args: string[]): string {
  return execFileSync("gh", args, { encoding: "utf8" });
}

export function readOpenPullRequests(): PullRequest[] {
  return JSON.parse(gh(["pr", "list", "--state", "open", "--limit", "1000", "--json", "headRefOid,author"])) as PullRequest[];
}

export function setStatus(commit: string, state: State, description: string) {
  gh([
    "api",
    "--silent",
    `repos/{owner}/{repo}/statuses/${commit}`,
    "-f",
    `state=${state}`,
    "-f",
    `context=${STATUS_NAME}`,
    "-f",
    `description=${description}`,
  ]);
  console.log(`Set "${STATUS_NAME}" to ${state} on ${commit}: ${description}`);
}
