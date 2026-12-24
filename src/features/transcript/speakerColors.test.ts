import { describe, expect, it } from "vitest";
import type { TranscriptSegment } from "../../lib/api";
import { PALETTE_SIZE, speakerName, withSpeakers, type SpeakerColors } from "./speakerColors";

let nextId = 1;

function line(source: "me" | "them", speaker: string | null, startMs = 0): TranscriptSegment {
  return {
    id: nextId++,
    meetingId: 1,
    source,
    startMs,
    endMs: startMs + 1000,
    text: "Hello.",
    language: "en",
    speaker,
    edited: false,
  };
}

const NAMES = Array.from({ length: 12 }, (_, i) => `Speaker ${i + 1}`);
const empty: SpeakerColors = new Map();

describe("speakerName", () => {
  it("is the trimmed name of a named participant", () => {
    expect(speakerName(line("them", "  Ava Stone "))).toBe("Ava Stone");
  });

  it("is null for an unnamed participant", () => {
    expect(speakerName(line("them", null))).toBeNull();
    expect(speakerName(line("them", "   "))).toBeNull();
  });

  it("is null for Me", () => {
    expect(speakerName(line("me", "Ava Stone"))).toBeNull();
  });
});

describe("withSpeakers", () => {
  it("gives the first ten speakers different colors in the order they first speak", () => {
    const colors = withSpeakers(
      empty,
      NAMES.slice(0, PALETTE_SIZE).map((name) => line("them", name)),
    );

    expect(NAMES.slice(0, PALETTE_SIZE).map((name) => colors.get(name))).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
  });

  it("starts again at the first color after the tenth speaker", () => {
    const colors = withSpeakers(
      empty,
      NAMES.map((name) => line("them", name)),
    );

    expect(colors.get("Speaker 11")).toBe(1);
    expect(colors.get("Speaker 12")).toBe(2);
  });

  it("keeps one color for all lines of a speaker", () => {
    const colors = withSpeakers(empty, [
      line("them", "Ava Stone"),
      line("them", "Ben Ito"),
      line("them", "Ava Stone"),
      line("them", " Ava Stone "),
    ]);

    expect([...colors]).toEqual([
      ["Ava Stone", 1],
      ["Ben Ito", 2],
    ]);
  });

  it("gives no color to Me or to unnamed participants", () => {
    const colors = withSpeakers(empty, [line("me", null), line("them", null), line("them", "Ava Stone")]);

    expect([...colors]).toEqual([["Ava Stone", 1]]);
  });

  it("keeps existing colors when an earlier line from a new speaker arrives late", () => {
    const first = withSpeakers(empty, [line("them", "Ava Stone", 5000), line("them", "Ben Ito", 9000)]);
    const later = withSpeakers(first, [
      line("them", "Cara Diaz", 1000),
      line("them", "Ava Stone", 5000),
      line("them", "Ben Ito", 9000),
    ]);

    expect(later.get("Ava Stone")).toBe(1);
    expect(later.get("Ben Ito")).toBe(2);
    expect(later.get("Cara Diaz")).toBe(3);
  });

  it("keeps the colors of the next speakers when all lines of a speaker are removed", () => {
    const first = withSpeakers(empty, [line("them", "Ava Stone"), line("them", "Ben Ito")]);
    const afterRemoval = withSpeakers(first, [line("them", "Ben Ito"), line("them", "Cara Diaz")]);

    expect(afterRemoval.get("Ben Ito")).toBe(2);
    expect(afterRemoval.get("Cara Diaz")).toBe(3);
  });

  it("returns the same map when no new speaker speaks", () => {
    const colors = withSpeakers(empty, [line("them", "Ava Stone")]);

    expect(withSpeakers(colors, [line("them", "Ava Stone"), line("me", null)])).toBe(colors);
  });
});
