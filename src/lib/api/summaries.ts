import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface SummaryInstructions {
  default: string;
  rules: string;
  custom: string | null;
  maxChars: number;
}

export interface Summary {
  id: number;
  meetingId: number;
  uptoMs: number;
  isFinal: boolean;
  bodyMarkdown: string;
  modelId: string;
  createdAt: number;
  edited: boolean;
  canRestore: boolean;
}

export type SummaryStage = { stage: "loading" } | { stage: "reading"; part: number; parts: number } | { stage: "writing" };

export type SummaryProgress = SummaryStage & { meetingId: number };

export interface SummaryText {
  meetingId: number;
  text: string;
}

export interface SummaryDone {
  meetingId: number;
  summary: Summary;
  title: string | null;
}

export interface SummaryFailed {
  meetingId: number;
  message: string;
  cancelled: boolean;
}

export const summariesApi = {
  summarizeMeeting: (meetingId: number) => invoke<void>("summarize_meeting", { meetingId }),
  cancelSummary: () => invoke<boolean>("cancel_summary"),
  activeSummary: () => invoke<number | null>("active_summary"),
  latestSummary: (meetingId: number) => invoke<Summary | null>("latest_summary", { meetingId }),
  editSummary: (meetingId: number, summaryId: number, text: string) =>
    invoke<Summary>("edit_summary", { meetingId, summaryId, text }),
  restorePreviousSummary: (meetingId: number, summaryId: number) =>
    invoke<Summary>("restore_previous_summary", { meetingId, summaryId }),
  summarizeOnStop: () => invoke<boolean>("summarize_on_stop"),
  setSummarizeOnStop: (enabled: boolean) => invoke<void>("set_summarize_on_stop", { enabled }),
  summaryInstructions: () => invoke<SummaryInstructions>("summary_instructions"),
  setSummaryInstructions: (text: string | null) =>
    invoke<SummaryInstructions>("set_summary_instructions", { text }),
  onSummaryProgress: (handler: (event: SummaryProgress) => void): Promise<UnlistenFn> =>
    listen<SummaryProgress>("summary:progress", (event) => handler(event.payload)),
  onSummaryText: (handler: (event: SummaryText) => void): Promise<UnlistenFn> =>
    listen<SummaryText>("summary:text", (event) => handler(event.payload)),
  onSummaryDone: (handler: (event: SummaryDone) => void): Promise<UnlistenFn> =>
    listen<SummaryDone>("summary:done", (event) => handler(event.payload)),
  onSummaryFailed: (handler: (event: SummaryFailed) => void): Promise<UnlistenFn> =>
    listen<SummaryFailed>("summary:failed", (event) => handler(event.payload)),
};
