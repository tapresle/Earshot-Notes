import { useEffect, useId, useRef, useState } from "react";
import { api, errorMessage, type TranscriptSegment } from "../../lib/api";

interface RenameSpeakerDialogProps {
  meetingId: number;
  name: string;
  lines: number;
  otherNames: string[];
  onRenamed: (segments: TranscriptSegment[]) => void;
  onClose: () => void;
}

export function RenameSpeakerDialog({ meetingId, name, lines, otherNames, onRenamed, onClose }: RenameSpeakerDialogProps) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(name);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    dialog.current?.showModal();
    field.current?.select();
  }, []);

  const next = value.trim();
  const merges = next !== name && otherNames.includes(next);

  async function rename() {
    if (!next) {
      setError("Type a name.");
      return;
    }
    if (next === name) {
      dialog.current?.close();
      return;
    }
    setSaving(true);
    setError(null);
    try {
      onRenamed(await api.renameSpeaker(meetingId, name, next));
      dialog.current?.close();
    } catch (e) {
      setError(errorMessage(e));
      setSaving(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="confirm-dialog"
      aria-labelledby={`${id}-title`}
      aria-describedby={`${id}-detail`}
      onClose={onClose}
      onCancel={(event) => saving && event.preventDefault()}
    >
      <form
        method="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          void rename();
        }}
      >
        <h2 id={`${id}-title`}>Rename {name}</h2>
        <p id={`${id}-detail`}>
          Changes {lines === 1 ? "1 line" : `${lines} lines`} in this meeting. Other meetings keep their names.
        </p>
        <label className="dialog-field">
          Name
          <input
            ref={field}
            className="vocabulary-input"
            list={`${id}-names`}
            value={value}
            maxLength={100}
            onChange={(e) => setValue(e.target.value)}
            disabled={saving}
          />
        </label>
        <datalist id={`${id}-names`}>
          {otherNames.map((other) => (
            <option key={other} value={other} />
          ))}
        </datalist>
        {merges && (
          <p className="field-warning" role="status">
            {next} is already in this meeting, so the two become one speaker.
          </p>
        )}
        {error && (
          <p className="field-error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" className="button" onClick={() => dialog.current?.close()} disabled={saving}>
            Cancel
          </button>
          <button type="submit" className="button primary" disabled={saving}>
            {saving ? "Renaming…" : merges ? "Merge" : "Rename"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
