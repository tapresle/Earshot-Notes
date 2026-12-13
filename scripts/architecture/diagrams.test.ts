import { describe, expect, it } from "vitest";
import { diagrams, renderPage } from "./diagrams.ts";
import { arrow, box, escapeXml, markerColor, svgDocument, textBaselines } from "./svg.ts";

describe("svg", () => {
  it("escapes text that would break the markup", () => {
    expect(escapeXml(`a < b & "c" > d`)).toBe("a &lt; b &amp; &quot;c&quot; &gt; d");
  });

  it("centers the title and sub lines in a box", () => {
    expect(textBaselines(0, 70, 1, 2)).toEqual([23, 42, 58]);
  });

  it("splits box text on bars into separate lines", () => {
    const svg = box(0, 0, 100, 80, "One|Two", "three");
    expect(svg.match(/class="t"/g)).toHaveLength(2);
    expect(svg.match(/class="s"/g)).toHaveLength(1);
  });

  it("colors the arrowhead like the line", () => {
    expect(markerColor("d x")).toBe("x");
    expect(markerColor("me")).toBe("me");
    expect(markerColor("them")).toBe("them");
    expect(markerColor("d")).toBe("n");
  });

  it("adds a start marker only on two-way arrows", () => {
    expect(arrow([0, 0, 10, 0])).not.toContain("marker-start");
    expect(arrow([0, 0, 10, 0], { both: true })).toContain('marker-start="url(#n)"');
  });

  it("gives each image its own colors for dark mode", () => {
    const svg = svgDocument(10, 10, "A box", "");
    expect(svg).toContain("@media (prefers-color-scheme: dark)");
    expect(svg).toContain("<title>A box</title>");
  });
});

describe("overview page", () => {
  it("gives every diagram its own file", () => {
    const files = diagrams().map((diagram) => diagram.file);
    expect(new Set(files).size).toBe(files.length);
  });

  it("shows every diagram on the page", () => {
    const page = renderPage();
    for (const diagram of diagrams()) expect(page).toContain(`(overview/${diagram.file})`);
  });

  it("uses no en or em dashes", () => {
    const text = renderPage() + diagrams().map((diagram) => diagram.body + diagram.description).join("");
    expect(text).not.toMatch(/[–—]/);
  });
});
