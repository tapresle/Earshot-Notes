import { describe, expect, it } from "vitest";
import defaultTitle from "../../../src-tauri/tests/fixtures/shared/default-title.json";
import { savedSummary, seedMeeting } from "../../testing/fakeBackend";
import { summaryHtml, summaryMarkdown } from "./summaryCopy";

const meeting = (title: string) => ({
  ...seedMeeting(1, title),
  createdAt: new Date(2026, 11, 22, 23, 50).getTime(),
  startedAt: new Date(2026, 11, 23, 0, 10).getTime(),
});

const markdown = (title: string, body: string, isFinal = true) =>
  summaryMarkdown(meeting(title), savedSummary(1, body, isFinal), "en-US");

describe("summaryMarkdown", () => {
  it("starts with the title and the date the recording started, then the whole summary", () => {
    expect(markdown("Budget review", "## Decisions\n- Cut travel\n\n## Personal notes\n- Call Dana\n")).toBe(
      "# Budget review, December 23, 2026\n\n## Decisions\n- Cut travel\n\n## Personal notes\n- Call Dana",
    );
  });

  it("uses the date the meeting was created when nothing was recorded", () => {
    const notesOnly = { ...meeting("Budget review"), startedAt: null };

    expect(summaryMarkdown(notesOnly, savedSummary(1, "- Cut travel"), "en-US")).toBe(
      "# Budget review, December 22, 2026\n\n- Cut travel",
    );
  });

  it("starts with only the date when the meeting is untitled", () => {
    expect(markdown(defaultTitle.title, "- Cut travel")).toBe("# December 23, 2026\n\n- Cut travel");
  });

  it("says a partial summary is partial", () => {
    expect(markdown("Budget review", "- so far", false)).toBe(
      "# Budget review, December 23, 2026\n\nPartial summary, up to 00:12:34 into the meeting.\n\n- so far",
    );
  });

  it("doesn't call a final summary partial", () => {
    expect(markdown("Budget review", "- Cut travel")).not.toContain("Partial");
  });
});

describe("summaryHtml", () => {
  it("formats headings, nested lists, and numbered lists", () => {
    const html = summaryHtml(markdown("Budget review", "## Next steps\n1. Book room\n   - Ask Dana\n2. Send invite"));

    expect(html).toContain("<h2>Budget review, December 23, 2026</h2>");
    expect(html).toContain("<h3>Next steps</h3>");
    expect(html).toContain("<ol><li>Book room<ul><li>Ask Dana</li></ul></li><li>Send invite</li></ol>");
  });

  it("keeps the number of a step after a paragraph", () => {
    expect(summaryHtml("1. Book room\n\nDana has the list.\n\n2. Send invite")).toContain(
      '<ol start="2"><li>Send invite</li></ol>',
    );
  });

  it("keeps HTML from the model and the title as text", () => {
    const html = summaryHtml(markdown("<b>Q1</b>", '- <img src=x onerror="alert(1)">'));

    expect(html).not.toContain("<img");
    expect(html).not.toContain("<b>");
    expect(html).toContain("&lt;img");
    expect(html).toContain("&lt;b&gt;Q1&lt;/b&gt;");
  });

  it("keeps Markdown punctuation in the title as text", () => {
    const html = summaryHtml(markdown("**Q1** `plan` C:\\*", "- Cut travel"));

    expect(html).toContain("<h2>**Q1** `plan` C:\\*, December 23, 2026</h2>");
  });
});
