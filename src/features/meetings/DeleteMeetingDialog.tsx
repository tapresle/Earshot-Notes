import { type Ref, useImperativeHandle, useRef, useState } from "react";
import { api, errorMessage } from "../../lib/api";

export interface DeleteMeetingDialogHandle {
  open: () => void;
}

interface DeleteMeetingDialogProps {
  meetingId: number;
  title: string;
  onDeleted: (id: number) => void;
  onClose: () => void;
  ref?: Ref<DeleteMeetingDialogHandle>;
}

export function DeleteMeetingDialog({ meetingId, title, onDeleted, onClose, ref }: DeleteMeetingDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [deleting, setDeleting] = useState(false);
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
    setDeleting(true);
    setError(null);
    try {
      await api.deleteMeeting(meetingId);
      onDeleted(meetingId);
    } catch (e) {
      setError(errorMessage(e));
      setDeleting(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="confirm-dialog"
      aria-labelledby="delete-meeting-title"
      aria-describedby="delete-meeting-detail"
      onClose={onClose}
      onCancel={(event) => deleting && event.preventDefault()}
    >
      <h2 id="delete-meeting-title">Delete “{title}”?</h2>
      <p id="delete-meeting-detail">Its notes, transcript, summary, and chat are deleted too. You can't undo this.</p>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="dialog-actions">
        <button type="button" className="button" ref={cancel} onClick={() => dialog.current?.close()} disabled={deleting}>
          Cancel
        </button>
        <button type="button" className="button danger" onClick={() => void confirm()} disabled={deleting}>
          {deleting ? "Deleting…" : "Delete meeting"}
        </button>
      </div>
    </dialog>
  );
}
