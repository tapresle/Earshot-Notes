import { useState } from "react";
import { api, errorMessage } from "../../lib/api";

interface RemoveMarkButtonProps {
  segmentId: number;
  time: string;
  onRemoved: () => void;
  onFailed: (message: string) => void;
}

export function RemoveMarkButton({ segmentId, time, onRemoved, onFailed }: RemoveMarkButtonProps) {
  const [removing, setRemoving] = useState(false);

  async function remove() {
    if (removing) return;
    setRemoving(true);
    try {
      await api.removeMarks(segmentId);
      onRemoved();
    } catch (error) {
      onFailed(errorMessage(error));
    } finally {
      setRemoving(false);
    }
  }

  return (
    <button type="button" className="segment-action" aria-label={`Remove mark from line at ${time}`} onClick={() => void remove()}>
      Remove mark
    </button>
  );
}
