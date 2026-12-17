import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type CallStart, type NotificationPermission } from "../../lib/api";
import { SwitchRow } from "./SwitchRow";

export function RecordingSection() {
  return (
    <section className="settings-section" aria-labelledby="recording-heading">
      <h2 id="recording-heading">Recording</h2>
      <SwitchRow
        label="Start recording when I create a new meeting"
        help="Saves a click at the start of a call. If another meeting is already recording, it keeps recording instead."
        read={api.recordNewMeetings}
        write={api.setRecordNewMeetings}
      />
      <RecordCallsRows />
      <SwitchRow
        label="Stop recording when a call ends"
        help="When Zoom, Slack, Discord, Microsoft Teams, or FaceTime holds the microphone for a few seconds while you record, the recording stops 5 seconds after that app lets go. This works whether or not Record calls automatically is on."
        read={api.stopWhenCallEnds}
        write={api.setStopWhenCallEnds}
      />
      <SwitchRow
        label="Summarize a meeting when I stop recording"
        help="Writes the summary with the local AI model once the last words are transcribed. A meeting that already has a summary keeps it."
        read={api.summarizeOnStop}
        write={api.setSummarizeOnStop}
      />
      <SwitchRow
        label="Show recording overlay"
        help="Shows a small waveform at the edge of the screen while a meeting records, over other apps and full-screen calls. The top waveform is your microphone, and the bottom one is system audio. Drag it to move it, or click it to open Earshot Notes. It can show in a screen share or a screen recording."
        read={api.recordingOverlay}
        write={api.setRecordingOverlay}
      />
    </section>
  );
}

function RecordCallsRows() {
  const [on, setOn] = useState(false);
  const read = useCallback(async () => {
    const enabled = await api.recordCalls();
    setOn(enabled);
    return enabled;
  }, []);
  const write = useCallback(async (enabled: boolean) => {
    await api.setRecordCalls(enabled);
    setOn(enabled);
  }, []);

  return (
    <>
      <SwitchRow
        label="Record calls automatically"
        help="Notices when Zoom, Slack, Discord, Microsoft Teams, or FaceTime uses the microphone for a few seconds. Calls in other apps or in a browser aren't recorded. A recording stops 5 seconds after the app lets go."
        read={read}
        write={write}
      />
      {on && <CallStartRow />}
    </>
  );
}

const CALL_START_CHOICES: { value: CallStart; label: string }[] = [
  { value: "ask", label: "Ask me first" },
  { value: "record", label: "Record right away" },
];

function CallStartRow() {
  const [start, setStart] = useState<CallStart | null>(null);
  const [permission, setPermission] = useState<NotificationPermission | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    api
      .callStart()
      .then(setStart)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  useEffect(() => {
    let current = true;
    const check = () => {
      api
        .notificationPermission()
        .then((value) => {
          if (current) setPermission(value);
        })
        .catch(() => {
        });
    };
    check();
    window.addEventListener("focus", check);
    return () => {
      current = false;
      window.removeEventListener("focus", check);
    };
  }, []);

  async function choose(value: CallStart) {
    setSaved(false);
    setError(null);
    try {
      await api.setCallStart(value);
      setStart(value);
      setSaved(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <>
      {start !== null && (
        <div className="settings-row">
          <label htmlFor="call-start">When a call starts</label>
          <select id="call-start" value={start} onChange={(e) => void choose(e.target.value as CallStart)}>
            {CALL_START_CHOICES.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </div>
      )}
      <p className="settings-help">
        Ask me first shows a notification with Record and Not now. With no answer in 15 seconds, the call isn't
        recorded. Record right away starts recording and shows a notification that it did.
      </p>
      {start === "ask" && permission === "denied" && (
        <p className="field-warning">
          Notifications are off for Earshot Notes, so calls can't ask and aren't recorded. Turn them on in System
          Settings &gt; Notifications, or choose Record right away.
        </p>
      )}
      {start === "ask" && permission === "notAsked" && (
        <p className="field-warning">
          Earshot Notes hasn't been allowed to show notifications yet, so calls can't ask and aren't recorded. Allow
          them when macOS asks, or in System Settings &gt; Notifications.
        </p>
      )}
      {saved && (
        <p className="settings-saved" role="status">
          Saved
        </p>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
