import { type FormEvent, useEffect, useRef, useState } from "react";
import { api, errorMessage, type LockedMeetings, type RestoredMeetings } from "../../lib/api";
import { fileSize } from "./sizes";

const AUDIO_MOVES_LATER =
  " Their kept audio couldn't be moved yet. Earshot Notes tries again the next time that it opens.";

function restoredMessage({ meetings, audioMoved }: RestoredMeetings): string {
  const restored = `Restored ${meetings} ${meetings === 1 ? "meeting" : "meetings"}.`;
  return audioMoved ? restored : restored + AUDIO_MOVES_LATER;
}

type Step = "none" | "restoring" | "deleting";

export function LockedMeetingsSection({ recording, onRestored }: { recording: boolean; onRestored: () => void }) {
  const [locked, setLocked] = useState<LockedMeetings[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .lockedMeetings()
      .then(setLocked)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  function finished(name: string, message: string) {
    setLocked((current) => current.filter((meetings) => meetings.name !== name));
    setStatus(message);
  }

  if (locked.length === 0 && !status && !error) return null;

  return (
    <section className="settings-section" aria-labelledby="locked-heading">
      <h2 id="locked-heading">Locked meetings</h2>
      {locked.length > 0 && (
        <p className="settings-help">
          You continued without these meetings. Restore them with their recovery key, or delete them.
        </p>
      )}
      {locked.map((meetings) => (
        <LockedRow
          key={meetings.name}
          meetings={meetings}
          recording={recording}
          onStart={() => setStatus(null)}
          onRestored={(restored) => {
            finished(meetings.name, restoredMessage(restored));
            onRestored();
          }}
          onDeleted={() => finished(meetings.name, "Deleted the locked meetings.")}
        />
      ))}
      {status && (
        <p className="settings-saved" role="status">
          {status}
        </p>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

function LockedRow({
  meetings,
  recording,
  onStart,
  onRestored,
  onDeleted,
}: {
  meetings: LockedMeetings;
  recording: boolean;
  onStart: () => void;
  onRestored: (restored: RestoredMeetings) => void;
  onDeleted: () => void;
}) {
  const [step, setStep] = useState<Step>("none");
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const deleteRef = useRef<HTMLButtonElement>(null);
  const restoreRef = useRef<HTMLButtonElement>(null);
  const cancelled = useRef<Step>("none");
  const errorId = `${meetings.name}-error`;
  const busyId = `${meetings.name}-busy`;

  useEffect(() => {
    if (step === "deleting") cancelRef.current?.focus();
    if (step !== "none") return;
    if (cancelled.current === "deleting") deleteRef.current?.focus();
    if (cancelled.current === "restoring") restoreRef.current?.focus();
    cancelled.current = "none";
  }, [step]);

  function begin(next: Step) {
    onStart();
    setError(null);
    setStep(next);
  }

  function cancel() {
    cancelled.current = step;
    setError(null);
    setTyped("");
    setStep("none");
  }

  async function run(action: () => Promise<void>) {
    onStart();
    setError(null);
    setBusy(true);
    try {
      await action();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  const restore = (recoveryKey: string | null) =>
    run(async () => onRestored(await api.restoreLockedMeetings(meetings.name, recoveryKey)));

  const remove = () =>
    run(async () => {
      await api.deleteLockedMeetings(meetings.name);
      onDeleted();
    });

  function submit(event: FormEvent) {
    event.preventDefault();
    void restore(typed);
  }

  return (
    <div className="locked-meetings">
      <div className="settings-row">
        <span>
          Locked on {meetings.date} ({fileSize(meetings.sizeBytes)})
        </span>
        {step === "none" && (
          <>
            <button
              type="button"
              className="button"
              ref={restoreRef}
              onClick={() => (meetings.needsRecoveryKey ? begin("restoring") : void restore(null))}
              disabled={recording || busy}
              aria-describedby={recording ? busyId : undefined}
            >
              Restore
            </button>
            <button
              type="button"
              className="button danger"
              ref={deleteRef}
              onClick={() => begin("deleting")}
              disabled={busy}
            >
              Delete
            </button>
          </>
        )}
      </div>
      {recording && (
        <p className="settings-help" id={busyId}>
          Stop recording to restore meetings.
        </p>
      )}
      {step === "restoring" && (
        <form onSubmit={submit}>
          <label className="dialog-field">
            Recovery key
            <input
              type="text"
              className="recovery-key-input"
              value={typed}
              onChange={(event) => setTyped(event.target.value)}
              aria-invalid={error !== null}
              aria-describedby={error === null ? undefined : errorId}
              autoComplete="off"
              autoCorrect="off"
              spellCheck={false}
              autoFocus
            />
          </label>
          <div className="settings-row">
            <button type="submit" className="button primary" disabled={busy || recording || typed.trim() === ""}>
              {busy ? "Restoring…" : "Restore meetings"}
            </button>
            <button type="button" className="button subtle" onClick={cancel} disabled={busy}>
              Cancel
            </button>
          </div>
        </form>
      )}
      {step === "deleting" && (
        <div className="model-remove-confirm" role="group" aria-label="Delete locked meetings">
          <span>
            Delete these meetings and their kept audio recordings? Even the recovery key can't bring them back. You can't
            undo this.
          </span>
          <button type="button" className="button danger" onClick={() => void remove()} disabled={busy}>
            {busy ? "Deleting…" : "Delete meetings and audio"}
          </button>
          <button type="button" className="button subtle" ref={cancelRef} onClick={cancel} disabled={busy}>
            Cancel
          </button>
        </div>
      )}
      {error && (
        <p className="field-error" id={errorId} role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
