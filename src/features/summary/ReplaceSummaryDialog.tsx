import { useEffect, useId, useRef } from "react";

export function ReplaceSummaryDialog({ onReplace, onClose }: { onReplace: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const detailId = useId();

  useEffect(() => dialog.current?.showModal(), []);

  const close = () => dialog.current?.close();

  return (
    <dialog ref={dialog} className="confirm-dialog" aria-labelledby={titleId} aria-describedby={detailId} onClose={onClose}>
      <h2 id={titleId}>Replace your edited summary?</h2>
      <p id={detailId}>
        The new summary comes from the transcript and your notes, so your edits don't carry over. To get them back, click{" "}
        <strong>Restore previous version</strong>.
      </p>
      <div className="dialog-actions">
        <button type="button" className="button" onClick={close}>
          Cancel
        </button>
        <button
          type="button"
          className="button primary"
          onClick={() => {
            close();
            onReplace();
          }}
        >
          Summarize
        </button>
      </div>
    </dialog>
  );
}
