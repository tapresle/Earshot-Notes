import { useEffect, useState } from "react";
import { api } from "../../lib/api";
import type { OpenMeeting } from "../meetings/useOpenMeeting";

export function useRecordingMeeting({ shown, openMeeting }: Pick<OpenMeeting, "shown" | "openMeeting">) {
  const [recordingMeetingId, setRecordingMeetingId] = useState<number | null>(null);

  useEffect(() => {
    api
      .activeRecording()
      .then((id) => setRecordingMeetingId(id ?? null))
      .catch((error) => {
        console.error("couldn't read the active recording", error);
        setRecordingMeetingId(null);
      });
  }, []);

  useEffect(() => {
    const unlisten = api.onRecordingChanged(({ meetingId }) => {
      setRecordingMeetingId(meetingId);
      if (meetingId === null || meetingId === shown.current.selectedId) return;
      openMeeting(meetingId);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [shown, openMeeting]);

  useEffect(() => {
    const unlisten = api.onMeetingOpen(({ meetingId }) => {
      const now = shown.current;
      if (now.view === "meetings" && now.selectedId === meetingId && now.meetings.some((m) => m.id === meetingId)) {
        return;
      }
      openMeeting(meetingId);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [shown, openMeeting]);

  return { recordingMeetingId, setRecordingMeetingId };
}
