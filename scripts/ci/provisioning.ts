import { execFileSync } from "node:child_process";

export interface Step {
  name: string;
  status: string;
  conclusion: string | null;
  number: number;
}

export interface Job {
  id: number;
  name: string;
  status: string;
  conclusion: string | null;
  runner_name: string | null;
  labels: string[];
  steps: Step[];
}

export interface Annotation {
  path: string;
  annotation_level: string;
  title: string;
  message: string;
}

export interface CheckedJob {
  job: Job;
  annotations: Annotation[];
}

const NOT_ACQUIRED = "was not acquired by Runner";

export function neverGotRunner(job: Job, annotations: Annotation[]): boolean {
  const ranNoSteps = job.steps.length === 0;
  const saysNotAcquired = annotations.some((annotation) => annotation.message.includes(NOT_ACQUIRED));
  return ranNoSteps && saysNotAcquired;
}

export function shouldRerun(jobs: CheckedJob[]): boolean {
  return jobs.some(({ job, annotations }) => neverGotRunner(job, annotations));
}

export function readRunId(argument: string | undefined): string {
  if (argument === undefined || !/^\d+$/.test(argument)) {
    throw new Error(`Expected a workflow run ID, got ${JSON.stringify(argument)}.`);
  }
  return argument;
}

function gh(args: string[]): string {
  return execFileSync("gh", args, { encoding: "utf8" });
}

function readFirstAttemptJobs(runId: string): Job[] {
  const response = JSON.parse(gh(["api", `repos/{owner}/{repo}/actions/runs/${runId}/attempts/1/jobs?per_page=100`])) as { jobs: Job[] };
  return response.jobs;
}

function readAnnotations(job: Job): Annotation[] {
  return JSON.parse(gh(["api", `repos/{owner}/{repo}/check-runs/${job.id}/annotations?per_page=100`])) as Annotation[];
}

function main() {
  const runId = readRunId(process.argv[2]);
  const jobs = readFirstAttemptJobs(runId).map((job) => ({ job, annotations: readAnnotations(job) }));
  if (!shouldRerun(jobs)) {
    console.log(`Run ${runId} failed for a reason other than a missing runner. Nothing to re-run.`);
    return;
  }
  console.log(`A job in run ${runId} never got a runner. Re-running the failed jobs one time.`);
  gh(["run", "rerun", runId, "--failed"]);
}

if (import.meta.main) {
  main();
}
