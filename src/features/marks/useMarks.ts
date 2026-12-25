import { useEffect, useState } from "react";
import { api, errorMessage, type Mark } from "../../lib/api";

export function useMarks(meetingId: number): {
  marks: Mark[];
  marksError: string | null;
  readMarksAgain: () => void;
} {
  const [marks, setMarks] = useState<Mark[]>([]);
  const [marksError, setMarksError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let newestRead = 0;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    function read() {
      const thisRead = ++newestRead;
      api
        .listMarks(meetingId)
        .then((listed) => {
          if (cancelled || thisRead !== newestRead) return;
          setMarks(listed);
          setMarksError(null);
        })
        .catch((error: unknown) => {
          if (!cancelled && thisRead === newestRead) setMarksError(errorMessage(error));
        });
    }

    api
      .onMarksChanged((change) => {
        if (change.meetingId === meetingId) read();
      })
      .then((stop) => (cancelled ? stop() : (unlisten = stop)))
      .catch((error: unknown) => console.error("couldn't subscribe to the marks", error))
      .finally(() => {
        if (!cancelled) read();
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [meetingId, attempt]);

  return { marks, marksError, readMarksAgain: () => setAttempt((n) => n + 1) };
}
