import { describe, expect, it } from "vitest";
import css from "../../styles.css?raw";
import { PALETTE_SIZE } from "./speakerColors";

const MIN_CONTRAST = 4.5;
const [light, dark] = css.split("@media (prefers-color-scheme: dark)");

function token(block: string, name: string): string {
  const match = block.match(new RegExp(`--${name}:\\s*(#[0-9a-f]{6});`, "i"));
  if (!match) throw new Error(`--${name} is missing or isn't a six-digit hex color`);
  return match[1];
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

const colors = Array.from({ length: PALETTE_SIZE }, (_, i) => i + 1);

describe("speaker palette", () => {
  it("has a rule for each color", () => {
    for (const n of colors) {
      expect(css).toMatch(new RegExp(`\\.speaker-color-${n} \\{\\s*color: var\\(--speaker-${n}\\);`));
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
