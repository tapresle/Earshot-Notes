// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const NOT_A_PULL_REQUEST_OF_THE_OWNER = "(github.event_name != 'pull_request' || github.event.pull_request.user.login != github.repository_owner)";

const macosJobs = [
  { workflow: "rust.yml", check: "rust", runner: "macos-26" },
  { workflow: "screenshots.yml", check: "screenshots", runner: "xcode-27" },
];

const readWorkflow = (name: string) => readFileSync(`.github/workflows/${name}`, "utf8");

describe("the workflow that reports the macOS checks", () => {
  const report = readWorkflow("macos-checks.yml");

  it("watches the workflows by the names that they have", () => {
    const names = macosJobs.map(({ workflow }) => /^name: (.+)$/m.exec(readWorkflow(workflow))?.[1]);
    expect(report).toContain(`    workflows: [${names.join(", ")}]\n`);
  });

  it("runs only code from main, and only for pull requests", () => {
    expect(report.match(/uses: actions\/checkout@/g)).toHaveLength(1);
    expect(report).toContain("          ref: ${{ github.event.repository.default_branch }}\n");
    expect(report).toContain("    if: github.event.workflow_run.event == 'pull_request'\n");
  });

  it("passes the commit of the run and the owner of the repository", () => {
    expect(report).toContain("      COMMIT: ${{ github.event.workflow_run.head_sha }}\n");
    expect(report).toContain("      OWNER: ${{ github.repository_owner }}\n");
    expect(report).toContain('      - run: node scripts/ci/report.ts "$COMMIT" "$OWNER"\n');
  });
});

describe("the macOS jobs", () => {
  for (const { workflow, check, runner } of macosJobs) {
    it(`skips the job in ${workflow} only for pull requests from the owner`, () => {
      const text = readWorkflow(workflow);
      expect(text).toContain(`    if: needs.changes.outputs.${check} == 'true' && ${NOT_A_PULL_REQUEST_OF_THE_OWNER}\n    runs-on: ${runner}\n`);
    });
  }
});
