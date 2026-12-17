import { describe, expect, it } from "vitest";
import { addLevel, BAR_COUNT, barHeight, MIN_HEIGHT } from "./levels";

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
  it("adds the newest level at the end and drops the oldest", () => {
    const history = [0.1, 0.2, 0.3, 0.4, 0.5];

    expect(addLevel(history, 0.6)).toEqual([0.2, 0.3, 0.4, 0.5, 0.6]);
  });

  it("keeps the number of bars the same", () => {
    expect(addLevel(new Array(BAR_COUNT).fill(0), 0.6)).toHaveLength(BAR_COUNT);
  });

  it("doesn't change the history it was given", () => {
    const history = [0, 0, 0, 0, 0];

    addLevel(history, 0.6);

    expect(history).toEqual([0, 0, 0, 0, 0]);
  });
});
