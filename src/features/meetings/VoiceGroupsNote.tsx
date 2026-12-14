import { useEffect, useState } from "react";
import { api } from "../../lib/api";

export function VoiceGroupsNote({ meetingId, initialError }: { meetingId: number; initialError: string | null }) {
  const [error, setError] = useState(initialError);

  useEffect(() => {
    const unlisten = api.onVoiceGroups((event) => {
      if (event.meetingId === meetingId) setError(event.error);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [meetingId]);

  if (!error) return null;
  return (
    <p className="field-warning" role="status">
      Speakers weren&apos;t grouped by voice, because {error}. The transcript keeps the names from the call.
    </p>
  );
}
