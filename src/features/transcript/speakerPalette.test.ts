import { describe, expect, it } from "vitest";
import theme from "../../styles/theme.css?raw";
import transcript from "../../styles/transcript.css?raw";
import { PALETTE_SIZE } from "./speakerColors";

const MIN_CONTRAST = 4.5;
const [light = "", dark = ""] = theme.split("@media (prefers-color-scheme: dark)");

function token(block: string, name: string): string {
  const color = block.match(new RegExp(`--${name}:\\s*(#[0-9a-f]{6});`, "i"))?.[1];
  if (color === undefined) throw new Error(`--${name} is missing or isn't a six-digit hex color`);
  return color;
}

function luminance(hex: string): number {
  const channel = (i: number) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

function contrast(a: string, b: string): number {
  const [la, lb] = [luminance(a), luminance(b)] as const;
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

const colors = Array.from({ length: PALETTE_SIZE }, (_, i) => i + 1);

describe("speaker palette", () => {
  it("has a rule for each color", () => {
    for (const n of colors) {
      expect(transcript).toMatch(new RegExp(`\\.speaker-color-${n} \\{\\s*color: var\\(--speaker-${n}\\);`));
    }
  });

  for (const [theme, block] of [
    ["light", light],
    ["dark", dark],
  ] as const) {
    it(`reads at ${MIN_CONTRAST}:1 or more against the transcript in ${theme} mode`, () => {
      const background = token(block, "surface-1");
      for (const n of colors) {
        const color = token(block, `speaker-${n}`);
        expect(contrast(color, background), `--speaker-${n} ${color}`).toBeGreaterThanOrEqual(MIN_CONTRAST);
      }
    });

    it(`has ${PALETTE_SIZE} different colors in ${theme} mode`, () => {
      expect(new Set(colors.map((n) => token(block, `speaker-${n}`))).size).toBe(PALETTE_SIZE);
    });
  }
});
