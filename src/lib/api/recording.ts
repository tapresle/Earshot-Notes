import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface TranscriptSegment {
  id: number;
  meetingId: number;
  source: "me" | "them";
  startMs: number;
  endMs: number;
  text: string;
  language: string | null;
  speaker: string | null;
  edited: boolean;
}

export type Source = TranscriptSegment["source"];

export interface TranscriptPreview {
  meetingId: number;
  source: Source;
  startMs: number;
  text: string;
}

export interface SourceProblem {
  source: Source;
  message: string;
}

export interface StartReport {
  unavailable: SourceProblem[];
}

export interface RecordingIssue extends SourceProblem {
  meetingId: number;
}

export interface TranscriptRemoved {
  meetingId: number;
  ids: number[];
}

export interface RecordingChanged {
  meetingId: number | null;
}

export interface RecordingMuted {
  meetingId: number;
  muted: boolean;
}

export const recordingApi = {
  startRecording: (meetingId: number) => invoke<StartReport>("start_recording", { meetingId }),
  stopRecording: () => invoke<number | null>("stop_recording"),
  activeRecording: () => invoke<number | null>("active_recording"),
  recordingMuted: () => invoke<boolean>("recording_muted"),
  setRecordingMuted: (muted: boolean) => invoke<void>("set_recording_muted", { muted }),
  listTranscript: (meetingId: number) => invoke<TranscriptSegment[]>("list_transcript", { meetingId }),
  onTranscriptSegment: (handler: (segment: TranscriptSegment) => void): Promise<UnlistenFn> =>
    listen<TranscriptSegment>("transcript:segment", (event) => handler(event.payload)),
  onTranscriptPreview: (handler: (preview: TranscriptPreview) => void): Promise<UnlistenFn> =>
    listen<TranscriptPreview>("transcript:preview", (event) => handler(event.payload)),
  onTranscriptRemoved: (handler: (removed: TranscriptRemoved) => void): Promise<UnlistenFn> =>
    listen<TranscriptRemoved>("transcript:removed", (event) => handler(event.payload)),
  onRecordingIssue: (handler: (issue: RecordingIssue) => void): Promise<UnlistenFn> =>
    listen<RecordingIssue>("recording:issue", (event) => handler(event.payload)),
  onRecordingChanged: (handler: (change: RecordingChanged) => void): Promise<UnlistenFn> =>
    listen<RecordingChanged>("recording:changed", (event) => handler(event.payload)),
  onRecordingMuted: (handler: (change: RecordingMuted) => void): Promise<UnlistenFn> =>
    listen<RecordingMuted>("recording:muted", (event) => handler(event.payload)),
  recordNewMeetings: () => invoke<boolean>("record_new_meetings"),
  setRecordNewMeetings: (enabled: boolean) => invoke<void>("set_record_new_meetings", { enabled }),
};
