import { useState } from "react";
import { api, errorMessage, type Meeting } from "../../lib/api";
import { startRecording, type StartOutcome } from "../recording/startRecording";

interface NewMeetingOptions {
  recordingMeetingId: number | null;
  onRecordingStarted: (meetingId: number) => void;
  onCreated: (meeting: Meeting) => void;
}

export function useNewMeeting({ recordingMeetingId, onRecordingStarted, onCreated }: NewMeetingOptions) {
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [newRecording, setNewRecording] = useState<{ meetingId: number; start: Promise<StartOutcome> } | null>(null);

  async function createMeeting() {
    setCreating(true);
    setCreateError(null);
    try {
      const [meeting, record] = await Promise.all([
        api.createMeeting(),
        api.recordNewMeetings().catch((error) => {
          console.error("couldn't read whether to record new meetings", error);
          return false;
        }),
      ]);
      const start = record && recordingMeetingId === null ? recordNewMeeting(meeting.id) : null;
      setNewRecording(start && { meetingId: meeting.id, start });
      onCreated(meeting);
    } catch (error) {
      setCreateError(errorMessage(error));
    } finally {
      setCreating(false);
    }
  }

  function recordNewMeeting(meetingId: number): Promise<StartOutcome> {
    const start = startRecording(meetingId);
    void start.then((outcome) => {
      if (outcome.ok) onRecordingStarted(meetingId);
    });
    return start;
  }

  return { creating, createError, createMeeting, newRecording, newRecordingShown: () => setNewRecording(null) };
}
