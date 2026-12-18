import { describe, expect, it } from "vitest";
import { addLevel, BAR_COUNT, barHeight, MAX_LOW, MIN_HEIGHT, SCALE_TOP, silentWave, type Wave } from "./levels";

function decibels(level: number): number {
  return 10 ** (level / 20);
}

const lowest = () => 0;
const highest = () => 1;

describe("barHeight", () => {
  it("draws loud speech between 80% and 100%, from the random value", () => {
    expect(barHeight(0.5, lowest)).toBeCloseTo(MAX_LOW, 10);
    expect(barHeight(0.5, highest)).toBeCloseTo(1, 10);
    expect(barHeight(decibels(-10), lowest)).toBeCloseTo(MAX_LOW, 10);
  });

  it("draws a level just below the loudest at most 90%, with no random height", () => {
    let asked = false;
    const height = barHeight(decibels(-10.1), () => {
      asked = true;
      return 1;
    });

    expect(height).toBeLessThanOrEqual(SCALE_TOP);
    expect(height).toBeGreaterThan(0.85);
    expect(asked).toBe(false);
  });

  it("draws normal speech near the middle", () => {
    expect(barHeight(decibels(-20), highest)).toBeGreaterThan(0.5);
    expect(barHeight(decibels(-20), highest)).toBeLessThan(0.65);
  });

  it("draws quiet speech as a short bar", () => {
    expect(barHeight(decibels(-35), highest)).toBeLessThan(0.3);
  });

  it("draws louder speech as a taller bar", () => {
    const heights = [-40, -30, -20, -15].map((level) => barHeight(decibels(level), highest));

    expect(heights).toEqual([...heights].sort((a, b) => a - b));
    expect(new Set(heights).size).toBe(heights.length);
  });

  it("draws the noise floor of a microphone as the smallest bar", () => {
    expect(barHeight(decibels(-50), highest)).toBe(MIN_HEIGHT);
  });

  it("draws silence as the smallest bar, so the overlay never looks empty", () => {
    expect(barHeight(0, highest)).toBe(MIN_HEIGHT);
    expect(barHeight(0.0001, highest)).toBe(MIN_HEIGHT);
  });

  it("draws a value that isn't a number as the smallest bar", () => {
    expect(barHeight(Number.NaN, highest)).toBe(MIN_HEIGHT);
  });
});

describe("addLevel", () => {
  const quiet: Wave = silentWave();
  const add = (wave: Wave, source: "me" | "them", rms: number) => addLevel(wave, source, rms, lowest);

  it("starts with every bar at the smallest height", () => {
    expect(quiet.bars).toEqual(new Array<number>(BAR_COUNT).fill(MIN_HEIGHT));
  });

  it("waits for the other source before it draws a bar", () => {
    const wave = add(quiet, "me", 0.5);

    expect(wave.bars).toEqual(quiet.bars);
  });

  it("draws the louder source when a source sends its next level", () => {
    const wave = add(add(add(quiet, "me", 0.02), "them", 0.4), "me", 0.01);

    expect(wave.bars.at(-1)).toBe(barHeight(0.4, lowest));
    expect(wave.bars.slice(0, -1)).toEqual(quiet.bars.slice(1));
  });

  it("draws the microphone when it is the louder source", () => {
    const wave = add(add(add(quiet, "them", 0.001), "me", 0.05), "them", 0.002);

    expect(wave.bars.at(-1)).toBe(barHeight(0.05, lowest));
  });

  it("keeps drawing when only one source sends levels", () => {
    const wave = add(add(add(quiet, "them", 0.02), "them", 0.03), "them", 0.01);

    expect(wave.bars.slice(-2)).toEqual([barHeight(0.02, lowest), barHeight(0.03, lowest)]);
  });

  it("stops drawing a source that stopped sending levels", () => {
    const wave = add(add(add(add(quiet, "me", 0.5), "them", 0.01), "them", 0.01), "them", 0.01);

    expect(wave.bars.at(-1)).toBe(barHeight(0.01, lowest));
  });

  it("keeps the random height of a loud bar while the wave moves", () => {
    const randoms = [0.25, 0.75];
    const next = () => randoms.shift() ?? 0;
    const loud = addLevel(addLevel(quiet, "me", 0.5, next), "me", 0.5, next);

    const moved = addLevel(addLevel(loud, "me", 0.001, next), "me", 0.001, next);

    expect(loud.bars.at(-1)).toBeCloseTo(0.85, 10);
    expect(moved.bars.at(-3)).toBe(loud.bars.at(-1));
  });

  it("keeps the number of bars the same", () => {
    const wave = add(add(quiet, "me", 0.6), "me", 0.6);

    expect(wave.bars).toHaveLength(BAR_COUNT);
  });

  it("doesn't change the wave it was given", () => {
    const pending = add(quiet, "me", 0.6);

    add(pending, "me", 0.6);

    expect(pending).toEqual({ bars: quiet.bars, waiting: { me: 0.6 } });
  });
});
