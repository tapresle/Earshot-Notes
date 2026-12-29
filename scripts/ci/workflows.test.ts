// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const NOT_A_PULL_REQUEST_OF_THE_OWNER = "(github.event_name != 'pull_request' || github.event.pull_request.user.login != github.repository_owner)";

const macosJobs = [
  { workflow: "rust.yml", check: "rust", runner: "macos-26" },
  { workflow: "screenshots.yml", check: "screenshots", runner: "xcode-27" },
];

describe("the macOS jobs", () => {
  for (const { workflow, check, runner } of macosJobs) {
    it(`skips the job in ${workflow} only for pull requests from the owner`, () => {
      const text = readFileSync(`.github/workflows/${workflow}`, "utf8");
      expect(text).toContain(`    if: needs.changes.outputs.${check} == 'true' && ${NOT_A_PULL_REQUEST_OF_THE_OWNER}\n    runs-on: ${runner}\n`);
    });
  }
});
