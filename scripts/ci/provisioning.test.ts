// @vitest-environment node
import { describe, expect, it } from "vitest";
import { type Annotation, type CheckedJob, type Job, neverGotRunner, readRunId, shouldRerun } from "./provisioning";

const jobWithoutRunner: Job = {
  id: 154000585815,
  name: "Rust format, clippy, and tests",
  status: "completed",
  conclusion: "cancelled",
  runner_name: "",
  labels: ["macos-26"],
  steps: [],
};

const jobWithFailedStep: Job = {
  id: 154000585816,
  name: "Rust format, clippy, and tests",
  status: "completed",
  conclusion: "failure",
  runner_name: "GitHub Actions 1000000001",
  labels: ["macos-26"],
  steps: [
    { name: "Set up job", status: "completed", conclusion: "success", number: 1 },
    { name: "Run cargo test --workspace", status: "completed", conclusion: "failure", number: 2 },
  ],
};

const notAcquired: Annotation = {
  path: ".github",
  annotation_level: "failure",
  title: "",
  message: "The job was not acquired by Runner of type hosted even after multiple attempts",
};

const capacityNotice: Annotation = {
  path: ".github",
  annotation_level: "notice",
  title: "",
  message: "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.",
};

const timedOut: Annotation = {
  path: ".github",
  annotation_level: "failure",
  title: "",
  message: "The job has exceeded the maximum execution time of 1h0m0s",
};

describe("neverGotRunner", () => {
  it("is true for a job with no steps and the not acquired message", () => {
    expect(neverGotRunner(jobWithoutRunner, [notAcquired, capacityNotice])).toBe(true);
  });

  it("is false for a job with the message that also has steps", () => {
    expect(neverGotRunner(jobWithFailedStep, [notAcquired])).toBe(false);
  });

  it("is false for a job with no steps and no message", () => {
    expect(neverGotRunner(jobWithoutRunner, [capacityNotice])).toBe(false);
    expect(neverGotRunner(jobWithoutRunner, [])).toBe(false);
  });

  it("is false for a job that stopped at its own timeout", () => {
    expect(neverGotRunner(jobWithFailedStep, [timedOut])).toBe(false);
  });
});

describe("shouldRerun", () => {
  const checked = (job: Job, annotations: Annotation[]): CheckedJob => ({ job, annotations });

  it("re-runs when a job never got a runner", () => {
    expect(shouldRerun([checked(jobWithoutRunner, [notAcquired, capacityNotice])])).toBe(true);
  });

  it("does not re-run when a step failed", () => {
    expect(shouldRerun([checked(jobWithFailedStep, [])])).toBe(false);
  });

  it("does not re-run when no job is without a runner", () => {
    expect(shouldRerun([checked(jobWithFailedStep, [timedOut]), checked(jobWithoutRunner, [capacityNotice])])).toBe(false);
    expect(shouldRerun([])).toBe(false);
  });
});

describe("readRunId", () => {
  it("accepts a numeric run ID", () => {
    expect(readRunId("49962397220")).toBe("49962397220");
  });

  it("refuses a missing or non-numeric run ID", () => {
    expect(() => readRunId(undefined)).toThrow("Expected a workflow run ID");
    expect(() => readRunId("")).toThrow("Expected a workflow run ID");
    expect(() => readRunId("123 --repo other/repo")).toThrow("Expected a workflow run ID");
  });
});
