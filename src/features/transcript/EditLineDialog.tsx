import { useEffect, useId, useRef, useState } from "react";
import { api, errorMessage, type TranscriptSegment } from "../../lib/api";

const MAX_LINE_CHARS = 2000;

interface EditLineDialogProps {
  line: TranscriptSegment;
  onSaved: (line: TranscriptSegment) => void;
  onClose: () => void;
}

export function EditLineDialog({ line, onSaved, onClose }: EditLineDialogProps) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState(line.text);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    dialog.current?.showModal();
    field.current?.focus();
  }, []);

  const close = () => dialog.current?.close();

  async function save() {
    const next = text.trim();
    if (!next) {
      setError("Type what was said.");
      return;
    }
    if (next === line.text) {
      close();
      return;
    }
    await run(() => api.editTranscriptLine(line.id, next));
  }

  async function run(change: () => Promise<TranscriptSegment>) {
    setSaving(true);
    setError(null);
    try {
      onSaved(await change());
      close();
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
      onClose={onClose}
      onCancel={(event) => saving && event.preventDefault()}
    >
      <form
        method="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <h2 id={`${id}-title`}>Edit line</h2>
        <label className="dialog-field">
          What was said
          <textarea
            ref={field}
            className="vocabulary-input line-editor"
            rows={4}
            value={text}
            maxLength={MAX_LINE_CHARS}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Enter" || e.nativeEvent.isComposing) return;
              e.preventDefault();
              e.currentTarget.form?.requestSubmit();
            }}
            disabled={saving}
          />
        </label>
        {error && (
          <p className="field-error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          {line.edited && (
            <button
              type="button"
              className="button subtle dialog-action-start"
              onClick={() => void run(() => api.restoreTranscriptLine(line.id))}
              disabled={saving}
            >
              Restore original
            </button>
          )}
          <button type="button" className="button" onClick={close} disabled={saving}>
            Cancel
          </button>
          <button type="submit" className="button primary" disabled={saving}>
            {saving ? "Saving…" : "Save"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
