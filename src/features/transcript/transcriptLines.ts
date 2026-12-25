import type { TranscriptSegment } from "../../lib/api";
import { withSpeakers, type SpeakerColors } from "./speakerColors";

export interface TranscriptLines {
  segments: TranscriptSegment[];
  colors: SpeakerColors;
  removed: ReadonlySet<number>;
}

export const NO_LINES: TranscriptLines = { segments: [], colors: new Map(), removed: new Set() };

export function withLines(current: TranscriptLines, incoming: TranscriptSegment[]): TranscriptLines {
  const byId = new Map(current.segments.map((s) => [s.id, s]));
  for (const segment of incoming) byId.set(segment.id, segment);
  const segments = [...byId.values()]
    .filter((s) => !current.removed.has(s.id))
    .sort((a, b) => a.startMs - b.startMs || a.id - b.id);
  return { ...current, segments, colors: withSpeakers(current.colors, segments) };
}

export function withLiveLine(current: TranscriptLines, segment: TranscriptSegment): TranscriptLines {
  const wouldUndoAnEdit = !segment.edited && current.segments.some((s) => s.id === segment.id && s.edited);
  return wouldUndoAnEdit ? current : withLines(current, [segment]);
}

export function withoutLines(current: TranscriptLines, ids: number[]): TranscriptLines {
  return withLines({ ...current, removed: new Set([...current.removed, ...ids]) }, []);
}
