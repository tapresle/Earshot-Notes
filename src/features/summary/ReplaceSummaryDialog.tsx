import { useEffect, useId, useRef } from "react";

interface ReplaceSummaryDialogProps {
  replacesEdits: boolean;
  onReplace: () => void;
  onClose: () => void;
}

export function ReplaceSummaryDialog({ replacesEdits, onReplace, onClose }: ReplaceSummaryDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const detailId = useId();

  useEffect(() => dialog.current?.showModal(), []);

  const close = () => dialog.current?.close();

  return (
    <dialog ref={dialog} className="confirm-dialog" aria-labelledby={titleId} aria-describedby={detailId} onClose={onClose}>
      <h2 id={titleId}>{replacesEdits ? "Replace your edited summary?" : "Lose your earlier edits?"}</h2>
      <p id={detailId}>
        {replacesEdits ? (
          <>
            The new summary comes from the transcript and your notes, so your edits don't carry over. To get them back,
            click <strong>Restore previous version</strong>.
          </>
        ) : (
          <>
            Your edits are in the version before this one. You can't restore them after a new summary. To keep them, cancel
            and click <strong>Restore previous version</strong>.
          </>
        )}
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
