import { useEffect, useId, useRef } from "react";
import { isTyping } from "../../lib/isTyping";
import type { SummaryDraft } from "./summaryDrafts";
import type { SummaryEdit } from "./useSummaryEdit";

export function SummaryEditor({ draft, edit }: { draft: SummaryDraft; edit: SummaryEdit }) {
  const field = useRef<HTMLTextAreaElement>(null);
  const hintId = useId();
  const errorId = useId();

  useEffect(() => {
    if (!isTyping()) field.current?.focus();
  }, [draft.error]);

  return (
    <form
      className="summary-editor"
      onSubmit={(event) => {
        event.preventDefault();
        void edit.save();
      }}
    >
      <textarea
        ref={field}
        className="notepad-body"
        aria-label="Summary text"
        aria-describedby={draft.error ? `${errorId} ${hintId}` : hintId}
        aria-invalid={draft.error ? true : undefined}
        value={draft.text}
        onChange={(event) => edit.change(event.target.value)}
        disabled={draft.saving}
      />
      {draft.error && (
        <p id={errorId} className="field-error" role="alert">
          {draft.error}
        </p>
      )}
      <div className="summary-editor-footer">
        <p id={hintId} className="summary-meta">
          Markdown works. To write a new summary, save or cancel first.
        </p>
        <button type="button" className="button" onClick={edit.cancel} disabled={draft.saving}>
          Cancel
        </button>
        <button type="submit" className="button primary" disabled={draft.saving}>
          {draft.saving ? "Saving…" : "Save"}
        </button>
      </div>
    </form>
  );
}
