import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Mark {
  id: number;
  fromMs: number;
  toMs: number;
}

export interface MarksChanged {
  meetingId: number;
}

export const marksApi = {
  markMoment: () => invoke<void>("mark_moment"),
  listMarks: (meetingId: number) => invoke<Mark[]>("list_marks", { meetingId }),
  removeMark: (markId: number) => invoke<void>("remove_mark", { markId }),
  removeMarks: (segmentId: number) => invoke<void>("remove_marks", { segmentId }),
  onMarksChanged: (handler: (change: MarksChanged) => void): Promise<UnlistenFn> =>
    listen<MarksChanged>("marks:changed", (event) => handler(event.payload)),
};
