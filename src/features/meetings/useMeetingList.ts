import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, type Meeting, type MeetingCursor, type MeetingMatches, type MeetingPage } from "../../lib/api";

export interface SearchResult {
  query: string;
  matches: ReadonlyMap<number, MeetingMatches>;
}

export const NO_SEARCH: SearchResult = { query: "", matches: new Map() };

export type MeetingListState =
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | {
      kind: "ready";
      meetings: Meeting[];
      next: MeetingCursor | null;
      search: SearchResult;
      loadingMore: boolean;
      moreError: string | null;
    };

export function appendPage(meetings: Meeting[], page: Pick<MeetingPage, "meetings">): Meeting[] {
  const loaded = new Set(meetings.map((m) => m.id));
  return [...meetings, ...page.meetings.filter((m) => !loaded.has(m.id))];
}

const byMeeting = (matches: MeetingMatches[]) => matches.map((found) => [found.meetingId, found] as const);

export function useMeetingList(query = "") {
  const [list, setList] = useState<MeetingListState>({ kind: "loading" });
  const generation = useRef(0);
  const busy = useRef(false);

  const loadFirstPage = useCallback(() => {
    const current = ++generation.current;
    busy.current = true;
    api.listMeetings(query).then(
      (page) => {
        if (current !== generation.current) return;
        busy.current = false;
        setList({
          kind: "ready",
          meetings: page.meetings,
          next: page.next,
          search: { query, matches: new Map(byMeeting(page.matches)) },
          loadingMore: false,
          moreError: null,
        });
      },
      (error) => {
        if (current !== generation.current) return;
        busy.current = false;
        setList({ kind: "error", message: errorMessage(error) });
      },
    );
  }, [query]);

  useEffect(loadFirstPage, [loadFirstPage]);

  const reload = useCallback(() => {
    setList({ kind: "loading" });
    loadFirstPage();
  }, [loadFirstPage]);

  const next = list.kind === "ready" ? list.next : null;
  const loadMore = useCallback(() => {
    if (next === null || busy.current) return;
    const current = generation.current;
    busy.current = true;
    setList((state) => (state.kind === "ready" ? { ...state, loadingMore: true, moreError: null } : state));
    api.listMeetings(query, next).then(
      (page) => {
        if (current !== generation.current) return;
        busy.current = false;
        setList((state) =>
          state.kind === "ready"
            ? {
                ...state,
                meetings: appendPage(state.meetings, page),
                next: page.next,
                search: { query, matches: new Map([...state.search.matches, ...byMeeting(page.matches)]) },
                loadingMore: false,
              }
            : state,
        );
      },
      (error) => {
        if (current !== generation.current) return;
        busy.current = false;
        setList((state) =>
          state.kind === "ready" ? { ...state, loadingMore: false, moreError: errorMessage(error) } : state,
        );
      },
    );
  }, [query, next]);

  const update = useCallback((change: (meetings: Meeting[]) => Meeting[]) => {
    setList((state) => (state.kind === "ready" ? { ...state, meetings: change(state.meetings) } : state));
  }, []);

  return { list, reload, loadMore, update };
}
