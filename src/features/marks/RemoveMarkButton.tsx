import { useState } from "react";
import { errorMessage } from "../../lib/api";

interface RemoveMarkButtonProps {
  label: string;
  remove: () => Promise<void>;
  onRemoved: () => void;
  onFailed: (message: string) => void;
}

export function RemoveMarkButton({ label, remove, onRemoved, onFailed }: RemoveMarkButtonProps) {
  const [removing, setRemoving] = useState(false);

  async function removeOnce() {
    if (removing) return;
    setRemoving(true);
    try {
      await remove();
      onRemoved();
    } catch (error) {
      onFailed(errorMessage(error));
    } finally {
      setRemoving(false);
    }
  }

  return (
    <button type="button" className="segment-action" aria-label={label} onClick={() => void removeOnce()}>
      Remove mark
    </button>
  );
}
