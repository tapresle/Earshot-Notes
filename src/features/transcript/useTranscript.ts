import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, type TranscriptSegment } from "../../lib/api";
import { NO_LINES, withLines, withLiveLine, withoutLines, type TranscriptLines } from "./transcriptLines";

export type TranscriptLoad = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready" };

interface OpenLines {
  meetingId: number | null;
  lines: TranscriptLines;
  load: TranscriptLoad;
}

const opened = (meetingId: number | null): OpenLines => ({ meetingId, lines: NO_LINES, load: { kind: "loading" } });

export function useTranscript(meetingId: number | null) {
  const [open, setOpen] = useState(() => opened(meetingId));
  const [listening, setListening] = useState(false);
  if (open.meetingId !== meetingId) setOpen(opened(meetingId));

  const change = useCallback((id: number, next: (current: OpenLines) => Partial<OpenLines>) => {
    setOpen((current) => (current.meetingId === id ? { ...current, ...next(current) } : current));
  }, []);

  const newestRead = useRef(0);
  const read = useCallback(
    (id: number) => {
      const thisRead = ++newestRead.current;
      const finish = (next: (current: OpenLines) => Partial<OpenLines>) => {
        if (thisRead === newestRead.current) change(id, next);
      };
      api
        .listTranscript(id)
        .then((loaded) => finish(({ lines }) => ({ lines: withLines(lines, loaded ?? []), load: { kind: "ready" } })))
        .catch((error: unknown) => finish(() => ({ load: { kind: "error", message: errorMessage(error) } })));
    },
    [change],
  );

  useEffect(() => {
    let cancelled = false;
    const subscriptions = [
      api.onTranscriptSegment((segment) =>
        change(segment.meetingId, ({ lines }) => ({ lines: withLiveLine(lines, segment) })),
      ),
      api.onTranscriptRemoved((event) =>
        change(event.meetingId, ({ lines }) => ({ lines: withoutLines(lines, event.ids) })),
      ),
    ];
    Promise.all(subscriptions)
      .catch((error: unknown) => console.error("couldn't subscribe to the transcript", error))
      .finally(() => {
        if (!cancelled) setListening(true);
      });
    return () => {
      cancelled = true;
      subscriptions.forEach((subscription) => subscription.then((stop) => stop()).catch(() => {}));
    };
  }, [change]);

  useEffect(() => {
    if (listening && meetingId !== null) read(meetingId);
  }, [listening, meetingId, read]);

  const readTranscriptAgain = useCallback(() => {
    if (meetingId !== null) read(meetingId);
  }, [meetingId, read]);

  const retryTranscript = useCallback(() => {
    if (meetingId === null) return;
    change(meetingId, () => ({ load: { kind: "loading" } }));
    read(meetingId);
  }, [meetingId, change, read]);

  const showChangedLines = useCallback(
    (changed: TranscriptSegment[]) => {
      const [first] = changed;
      if (first) change(first.meetingId, ({ lines }) => ({ lines: withLines(lines, changed) }));
    },
    [change],
  );

  return {
    segments: open.lines.segments,
    colors: open.lines.colors,
    load: open.load,
    readTranscriptAgain,
    retryTranscript,
    showChangedLines,
  };
}
