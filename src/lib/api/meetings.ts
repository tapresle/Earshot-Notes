import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Meeting {
  id: number;
  title: string;
  createdAt: number;
  startedAt: number | null;
  endedAt: number | null;
}

export interface MeetingCursor {
  createdAt: number;
  id: number;
}

export interface MeetingPage {
  meetings: Meeting[];
  next: MeetingCursor | null;
}

export const MEETING_PAGE_SIZE = 50;

export interface MeetingDetail extends Meeting {
  notesMarkdown: string;
  notesUpdatedAt: number;
  voiceGroupsError: string | null;
}

export interface MeetingOpen {
  meetingId: number;
}

export const meetingsApi = {
  createMeeting: (title = "") => invoke<Meeting>("create_meeting", { title }),
  listMeetings: (query = "", after: MeetingCursor | null = null, limit = MEETING_PAGE_SIZE) =>
    invoke<MeetingPage>("list_meetings", { query: query.trim() || null, after, limit }),
  getMeeting: (id: number) => invoke<MeetingDetail>("get_meeting", { id }),
  renameMeeting: (id: number, title: string) => invoke<string>("rename_meeting", { id, title }),
  updateNotes: (id: number, bodyMarkdown: string) => invoke<number>("update_notes", { id, bodyMarkdown }),
  deleteMeeting: (id: number) => invoke<void>("delete_meeting", { id }),
  onMeetingOpen: (handler: (open: MeetingOpen) => void): Promise<UnlistenFn> =>
    listen<MeetingOpen>("meeting:open", (event) => handler(event.payload)),
};
