import { invoke } from "@tauri-apps/api/core";
import type { TranscriptSegment } from "./recording";

export const correctionsApi = {
  editTranscriptLine: (segmentId: number, text: string) =>
    invoke<TranscriptSegment>("edit_transcript_line", { segmentId, text }),
  restoreTranscriptLine: (segmentId: number) =>
    invoke<TranscriptSegment>("restore_transcript_line", { segmentId }),
};
