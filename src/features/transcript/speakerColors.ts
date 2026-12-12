import type { TranscriptSegment } from "../../lib/api";

export const PALETTE_SIZE = 10;

export type SpeakerColors = ReadonlyMap<string, number>;

export function speakerName(segment: TranscriptSegment): string | null {
  return (segment.source === "them" && segment.speaker?.trim()) || null;
}

export function withSpeakers(colors: SpeakerColors, segments: readonly TranscriptSegment[]): SpeakerColors {
  let next: Map<string, number> | null = null;
  for (const segment of segments) {
    const name = speakerName(segment);
    if (!name || (next ?? colors).has(name)) continue;
    next ??= new Map(colors);
    next.set(name, (next.size % PALETTE_SIZE) + 1);
  }
  return next ?? colors;
}
