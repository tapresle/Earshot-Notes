import { useEffect, useRef, useState } from "react";
import type { TranscriptSegment } from "../../lib/api";

const MAX_LINE_CHARS = 2000;

interface EditLineFormProps {
  titleId: string;
  line: TranscriptSegment;
  saving: boolean;
  error: string | null;
  onSave: (text: string) => void;
  onRestore: () => void;
  onCancel: () => void;
}

export function EditLineForm({ titleId, line, saving, error, onSave, onRestore, onCancel }: EditLineFormProps) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState(line.text);

  useEffect(() => field.current?.focus(), [error]);

  return (
    <form
      method="dialog"
      onSubmit={(event) => {
        event.preventDefault();
        onSave(text.trim());
      }}
    >
      <h2 id={titleId}>Edit line</h2>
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
          <button type="button" className="button subtle dialog-action-start" onClick={onRestore} disabled={saving}>
            Restore original
          </button>
        )}
        <button type="button" className="button" onClick={onCancel} disabled={saving}>
          Cancel
        </button>
        <button type="submit" className="button primary" disabled={saving}>
          {saving ? "Saving…" : "Save"}
        </button>
      </div>
    </form>
  );
}
