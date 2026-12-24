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

export interface ExcerptPiece {
  text: string;
  matched: boolean;
}

export type SearchMatch = { excerpt: ExcerptPiece[] } & (
  | { place: "notes"; passage: string; segmentId: null; startMs: null }
  | { place: "summary"; passage: null; segmentId: null; startMs: null }
  | { place: "transcript"; passage: null; segmentId: number; startMs: number }
);

export const MAX_LISTED_MATCHES = 50;

export interface MeetingMatches {
  meetingId: number;
  total: number;
  best: SearchMatch;
}

export interface MeetingPage {
  meetings: Meeting[];
  next: MeetingCursor | null;
  matches: MeetingMatches[];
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
  meetingMatches: (id: number, query: string) => invoke<SearchMatch[]>("meeting_matches", { id, query }),
  getMeeting: (id: number) => invoke<MeetingDetail>("get_meeting", { id }),
  renameMeeting: (id: number, title: string) => invoke<string>("rename_meeting", { id, title }),
  updateNotes: (id: number, bodyMarkdown: string) => invoke<number>("update_notes", { id, bodyMarkdown }),
  deleteMeeting: (id: number) => invoke<void>("delete_meeting", { id }),
  onMeetingOpen: (handler: (open: MeetingOpen) => void): Promise<UnlistenFn> =>
    listen<MeetingOpen>("meeting:open", (event) => handler(event.payload)),
};
