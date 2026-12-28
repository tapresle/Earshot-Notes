import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, type Meeting, type SearchMatch } from "../../lib/api";
import type { Selection } from "./selection";

export type View = "meetings" | "settings" | "setup";

interface OpenMeetingOptions {
  meetings: Meeting[];
  updateMeetings: (change: (meetings: Meeting[]) => Meeting[]) => void;
  setSearch: (search: string) => void;
}

export function useOpenMeeting({ meetings, updateMeetings, setSearch }: OpenMeetingOptions) {
  const [view, setView] = useState<View>("meetings");
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [selection, setSelection] = useState<Selection>({ ids: [], anchor: null });
  const [openedMatch, setOpenedMatch] = useState<SearchMatch | null>(null);

  useEffect(() => {
    api
      .setupComplete()
      .then((complete) => !complete && setView("setup"))
      .catch((error) => console.error("couldn't read the setup state", error));
  }, []);

  const shown = useRef({ view, selectedId, meetings });
  useLayoutEffect(() => {
    shown.current = { view, selectedId, meetings };
  });
  const openRequest = useRef(0);

  const showMeeting = useCallback((id: number, match: SearchMatch | null = null) => {
    openRequest.current++;
    setSelectedId(id);
    setSelection({ ids: [id], anchor: id });
    setOpenedMatch(match);
    setView("meetings");
  }, []);
  const matchShown = useCallback(() => setOpenedMatch(null), []);

  const openMeeting = useCallback(
    (meetingId: number) => {
      const request = ++openRequest.current;
      const before = shown.current;
      api
        .getMeeting(meetingId)
        .then((meeting) => {
          const now = shown.current;
          if (request !== openRequest.current || now.view !== before.view || now.selectedId !== before.selectedId) {
            return;
          }
          if (!now.meetings.some((m) => m.id === meeting.id)) {
            updateMeetings((all) => (all.some((m) => m.id === meeting.id) ? all : [meeting, ...all]));
            setSearch("");
          }
          showMeeting(meeting.id);
        })
        .catch((error) => console.error("couldn't open the meeting from the menu bar", meetingId, error));
    },
    [updateMeetings, setSearch, showMeeting],
  );

  function selectOnlyOpenMeeting() {
    setSelection({ ids: selectedId === null ? [] : [selectedId], anchor: selectedId });
  }

  function closeDeletedMeeting(id: number) {
    setSelectedId((open) => (open === id ? null : open));
    setSelection((current) => ({
      ids: current.ids.filter((selected) => selected !== id),
      anchor: current.anchor === id ? null : current.anchor,
    }));
  }

  return {
    view,
    setView,
    selectedId,
    selection,
    setSelection,
    selectOnlyOpenMeeting,
    openedMatch,
    matchShown,
    shown,
    showMeeting,
    openMeeting,
    closeDeletedMeeting,
  };
}

export type OpenMeeting = ReturnType<typeof useOpenMeeting>;
