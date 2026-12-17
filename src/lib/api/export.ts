import { invoke } from "@tauri-apps/api/core";

export interface ExportReport {
  written: string[];
  failed: { title: string; message: string }[];
}

export interface FolderExport extends ExportReport {
  folder: string;
}

export const exportApi = {
  exportMeeting: (meetingId: number) => invoke<string | null>("export_meeting", { meetingId }),
  exportMeetings: (meetingIds: number[] | null) => invoke<FolderExport | null>("export_meetings", { meetingIds }),
};
