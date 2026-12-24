import { useEffect, useEffectEvent, useState } from "react";
import { api, errorMessage, type Source, type SourceProblem } from "../../lib/api";
import { sentence } from "../../lib/sentence";
import { MarkMoment } from "../marks/MarkMoment";
import { CONSENT_NOTICE } from "./consent";
import { startRecording, type StartOutcome } from "./startRecording";
import { useRecordingMuted } from "./useRecordingMuted";

interface RecordingControlsProps {
  meetingId: number;
  recordingMeetingId: number | null;
  onRecordingChange: (meetingId: number | null) => void;
  start?: Promise<StartOutcome>;
  onStartShown?: () => void;
}

const sourceName: Record<Source, string> = {
  me: "your microphone",
  them: "system audio",
};

export function RecordingControls({
  meetingId,
  recordingMeetingId,
  onRecordingChange,
  start,
  onStartShown,
}: RecordingControlsProps) {
  const [pending, setPending] = useState(start !== undefined);
  const [error, setError] = useState<string | null>(null);
  const [problems, setProblems] = useState<SourceProblem[]>([]);
  const muted = useRecordingMuted();
  const isRecording = recordingMeetingId === meetingId;

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    api
      .onRecordingIssue((issue) => {
        if (issue.meetingId !== meetingId) return;
        setProblems((current) => [...current.filter((p) => p.source !== issue.source), issue]);
      })
      .then((stop) => (cancelled ? stop() : (unlisten = stop)))
      .catch((e) => console.error("couldn't subscribe to recording issues", e));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [meetingId]);

  const showStart = useEffectEvent((outcome: StartOutcome) => {
    show(outcome);
    onStartShown?.();
  });
  useEffect(() => {
    if (!start) return;
    let cancelled = false;
    void start.then((outcome) => !cancelled && showStart(outcome));
    return () => {
      cancelled = true;
    };
  }, [start]);

  function show(outcome: StartOutcome) {
    if (outcome.ok) setProblems(outcome.problems);
    else setError(outcome.error);
    setPending(false);
  }

  async function toggle() {
    setPending(true);
    setError(null);
    if (!isRecording) {
      const outcome = await startRecording(meetingId);
      if (outcome.ok) onRecordingChange(meetingId);
      show(outcome);
      return;
    }
    try {
      await api.stopRecording();
      setProblems([]);
      onRecordingChange(null);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setPending(false);
    }
  }

  const missing = new Set(problems.map((p) => p.source));
  const capturing = (["me", "them"] as const).filter((s) => !missing.has(s)).map((s) => sourceName[s]);
  const label = pending ? (isRecording ? "Stopping…" : "Starting…") : isRecording ? "Stop recording" : "Start recording";

  return (
    <div className="recording-controls">
      <button
        type="button"
        className={`button ${isRecording ? "danger" : "primary"}`}
        onClick={() => void toggle()}
        disabled={pending}
      >
        {label}
      </button>
      {isRecording && !pending && <MarkMoment />}
      {isRecording && !pending && (
        <span className="recording-indicator" role="status">
          <span className="recording-dot" aria-hidden="true" />
          {capturing.length > 0 ? `Recording ${capturing.join(" and ")}` : "Recording stopped working"}
        </span>
      )}
      {!isRecording && !pending && (
        <>
          <p className="recording-hint">
            Use headphones for the best transcript. With speakers, your microphone also picks up the other side.
          </p>
          <p className="recording-hint">{CONSENT_NOTICE}</p>
        </>
      )}
      {isRecording && muted && (
        <p className="field-warning" role="status">
          Your microphone is muted in Earshot Notes.
        </p>
      )}
      {isRecording &&
        problems.map((problem) => (
          <p key={problem.source} className="field-warning" role="alert">
            {sentence(problem.message)}
          </p>
        ))}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
