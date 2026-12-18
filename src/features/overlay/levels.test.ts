import { describe, expect, it } from "vitest";
import { addLevel, BAR_COUNT, barHeight, MIN_HEIGHT, silentWave, type Wave } from "./levels";

describe("barHeight", () => {
  it("draws loud speech as a full bar", () => {
    expect(barHeight(0.5)).toBe(1);
  });

  it("draws quiet speech as a bar in the middle", () => {
    expect(barHeight(10 ** (-35 / 20))).toBeCloseTo(0.56, 2);
  });

  it("draws silence as the smallest bar, so the overlay never looks empty", () => {
    expect(barHeight(0)).toBe(MIN_HEIGHT);
    expect(barHeight(0.0001)).toBe(MIN_HEIGHT);
  });

  it("draws a value that isn't a number as the smallest bar", () => {
    expect(barHeight(Number.NaN)).toBe(MIN_HEIGHT);
  });
});

describe("addLevel", () => {
  const quiet: Wave = silentWave();

  it("waits for the other source before it draws a bar", () => {
    const wave = addLevel(quiet, "me", 0.5);

    expect(wave.bars).toEqual(quiet.bars);
  });

  it("draws the louder source when a source sends its next level", () => {
    const wave = addLevel(addLevel(addLevel(quiet, "me", 0.02), "them", 0.4), "me", 0.01);

    expect(wave.bars).toEqual([0, 0, 0, 0, 0.4]);
  });

  it("draws the microphone when it is the louder source", () => {
    const wave = addLevel(addLevel(addLevel(quiet, "them", 0.001), "me", 0.3), "them", 0.002);

    expect(wave.bars.at(-1)).toBe(0.3);
  });

  it("keeps drawing when only one source sends levels", () => {
    const wave = addLevel(addLevel(addLevel(quiet, "them", 0.2), "them", 0.3), "them", 0.1);

    expect(wave.bars.slice(-2)).toEqual([0.2, 0.3]);
  });

  it("stops drawing a source that stopped sending levels", () => {
    const wave = addLevel(addLevel(addLevel(addLevel(quiet, "me", 0.5), "them", 0.01), "them", 0.01), "them", 0.01);

    expect(wave.bars.at(-1)).toBe(0.01);
  });

  it("keeps the number of bars the same", () => {
    const wave = addLevel(addLevel(quiet, "me", 0.6), "me", 0.6);

    expect(wave.bars).toHaveLength(BAR_COUNT);
  });

  it("doesn't change the wave it was given", () => {
    const pending = addLevel(quiet, "me", 0.6);

    addLevel(pending, "me", 0.6);

    expect(pending).toEqual({ bars: [0, 0, 0, 0, 0], waiting: { me: 0.6 } });
  });
});
