import { invoke } from "@tauri-apps/api/core";
import type { TranscriptSegment } from "./recording";

export type VocabularyOffer = { term: string; heardAs: string } & (
  | { kind: "learn"; lines: number; meetings: number }
  | { kind: "blocked"; reason: string }
);

export interface EditedLine {
  line: TranscriptSegment;
  offer: VocabularyOffer | null;
}

export const correctionsApi = {
  editTranscriptLine: (segmentId: number, text: string) =>
    invoke<EditedLine>("edit_transcript_line", { segmentId, text }),
  restoreTranscriptLine: (segmentId: number) =>
    invoke<TranscriptSegment>("restore_transcript_line", { segmentId }),
  addMishearing: (term: string, heardAs: string) => invoke<number>("add_mishearing", { term, heardAs }),
};
