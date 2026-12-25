import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, errorMessage, type Mark } from "../../lib/api";

interface OpenMarks {
  meetingId: number | null;
  marks: Mark[];
  error: string | null;
}

const opened = (meetingId: number | null): OpenMarks => ({ meetingId, marks: [], error: null });

export function useMarks(meetingId: number | null) {
  const [open, setOpen] = useState(() => opened(meetingId));
  const [listening, setListening] = useState(false);
  if (open.meetingId !== meetingId) setOpen(opened(meetingId));

  const shownMeeting = useRef(meetingId);
  useLayoutEffect(() => {
    shownMeeting.current = meetingId;
  });

  const newestRead = useRef(0);
  const read = useCallback((id: number) => {
    const thisRead = ++newestRead.current;
    const finish = (next: (current: OpenMarks) => OpenMarks) => {
      if (thisRead !== newestRead.current) return;
      setOpen((current) => (current.meetingId === id ? next(current) : current));
    };
    api
      .listMarks(id)
      .then((marks) => finish((current) => ({ ...current, marks, error: null })))
      .catch((error: unknown) => finish((current) => ({ ...current, error: errorMessage(error) })));
  }, []);

  useEffect(() => {
    let cancelled = false;
    const subscription = api.onMarksChanged((change) => {
      if (change.meetingId === shownMeeting.current) read(change.meetingId);
    });
    subscription
      .catch((error: unknown) => console.error("couldn't subscribe to the marks", error))
      .finally(() => {
        if (!cancelled) setListening(true);
      });
    return () => {
      cancelled = true;
      subscription.then((stop) => stop()).catch(() => {});
    };
  }, [read]);

  useEffect(() => {
    if (listening && meetingId !== null) read(meetingId);
  }, [listening, meetingId, read]);

  const readMarksAgain = useCallback(() => {
    if (meetingId !== null) read(meetingId);
  }, [meetingId, read]);

  return { marks: open.marks, marksError: open.error, readMarksAgain };
}
