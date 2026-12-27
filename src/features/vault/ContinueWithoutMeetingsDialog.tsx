import { type Ref, useImperativeHandle, useRef, useState } from "react";
import { api, errorMessage } from "../../lib/api";

export interface ContinueDialogHandle {
  open: () => void;
}

export function ContinueWithoutMeetingsDialog({ onClose, ref }: { onClose: () => void; ref?: Ref<ContinueDialogHandle> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [moving, setMoving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useImperativeHandle(
    ref,
    () => ({
      open() {
        dialog.current?.showModal();
        cancel.current?.focus();
      },
    }),
    [],
  );

  async function confirm() {
    setMoving(true);
    setError(null);
    try {
      await api.setVaultAside();
    } catch (e) {
      setError(errorMessage(e));
      setMoving(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="confirm-dialog"
      aria-labelledby="continue-title"
      aria-describedby="continue-detail"
      onClose={onClose}
      onCancel={(event) => moving && event.preventDefault()}
    >
      <h2 id="continue-title">Continue without your meetings?</h2>
      <div id="continue-detail">
        <p>
          Earshot Notes will open with no meetings. Your current meetings stay on this Mac, locked. Nobody can open them
          without the recovery key.
        </p>
        <p>You can restore them later in Settings with your recovery key.</p>
      </div>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="dialog-actions">
        <button type="button" className="button" ref={cancel} onClick={() => dialog.current?.close()} disabled={moving}>
          Cancel
        </button>
        <button type="button" className="button danger" onClick={() => void confirm()} disabled={moving}>
          Continue without them
        </button>
      </div>
    </dialog>
  );
}
