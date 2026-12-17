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
