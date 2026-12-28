import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { GLOSSARY, PRINCIPLES, SECTIONS } from "./content.ts";
import { bigPicture } from "./drawings/app.ts";
import { type Diagram, svgDocument } from "./svg.ts";

export const OUTPUT_DIR = "docs/architecture/overview";
export const OUTPUT_PAGE = "docs/architecture/overview.md";

function image(diagram: Diagram): string {
  return `![${diagram.description}](overview/${diagram.file})`;
}

export function diagrams(): Diagram[] {
  return [bigPicture, ...SECTIONS.map((section) => section.diagram)];
}

export function renderPage(): string {
  const out = [
    "# Architecture overview",
    "",
    "[Architecture overview for developers](README.md)",
    "",
    "Earshot Notes records both sides of a meeting and turns the speech into text. Then a local AI can write a summary and answer questions. All of it happens on your Mac. These diagrams show the parts of the app and how they work together. You do not need to know how to code to read them.",
    "",
    "## Everything happens on your Mac",
    "",
    "Sound comes in from two places: your microphone and the sound that your Mac plays. Text, notes, and summaries go into one folder on your Mac. The app uses the internet only when you start a model download or press **Check for updates**.",
    "",
    image(bigPicture),
    "",
    "Solid lines happen in every meeting. Dashed lines happen only sometimes. Red dashed lines leave your Mac, and only when you ask.",
    "",
    "Three rules shape the design:",
    "",
    ...PRINCIPLES.map(([title, text]) => `- **${title}.** ${text}`),
  ];
  for (const section of SECTIONS) {
    out.push(
      "",
      `## ${section.heading}`,
      "",
      section.lead,
      "",
      image(section.diagram),
      "",
      ...section.notes.map((note) => `- ${note}`),
      "",
      `Code: ${section.code.map((path) => `\`${path}\``).join(", ")}`,
    );
  }
  out.push(
    "",
    "## Words on this page",
    "",
    "| Word | Meaning |",
    "|---|---|",
    ...GLOSSARY.map(([word, meaning]) => `| ${word} | ${meaning} |`),
    "",
    "## Changing this page",
    "",
    "`scripts/architecture/diagrams.ts` makes this page and the images in `overview/`. Do not edit them by hand. Change the script, then run `node scripts/architecture/diagrams.ts`.",
    "",
  );
  return out.join("\n");
}

export function writeAll(root: URL): void {
  const dir = new URL(`${OUTPUT_DIR}/`, root);
  mkdirSync(dir, { recursive: true });
  const files = new Set(diagrams().map((diagram) => diagram.file));
  for (const name of readdirSync(dir)) if (!files.has(name)) rmSync(new URL(name, dir));
  for (const diagram of diagrams()) {
    writeFileSync(new URL(diagram.file, dir), svgDocument(diagram.width, diagram.height, diagram.description, diagram.body));
  }
  writeFileSync(new URL(OUTPUT_PAGE, root), renderPage());
}

if (import.meta.main) {
  writeAll(new URL("../../", import.meta.url));
}
