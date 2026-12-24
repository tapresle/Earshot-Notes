import { useEffect, useState } from "react";
import { api, type Mark } from "../../lib/api";

export function useMarks(meetingId: number): Mark[] {
  const [marks, setMarks] = useState<Mark[]>([]);

  useEffect(() => {
    let newestRead = 0;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    function read() {
      const thisRead = ++newestRead;
      api
        .listMarks(meetingId)
        .then((listed) => {
          if (!cancelled && thisRead === newestRead) setMarks(listed);
        })
        .catch((error: unknown) => console.error("couldn't read the marks", error));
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
  }, [meetingId]);

  return marks;
}
