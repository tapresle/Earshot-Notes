import { type FormEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { api, errorMessage, type VaultStatus } from "../../lib/api";
import { ContinueWithoutMeetingsDialog, type ContinueDialogHandle } from "./ContinueWithoutMeetingsDialog";
import { VaultScreen } from "./VaultScreen";

type LockedReason = Extract<VaultStatus, { state: "locked" }>["reason"];

const EXPLANATIONS: Record<LockedReason, string> = {
  noKey: "Your meetings are encrypted, and this Mac has no key for them. This happens after a move to a new Mac.",
  keyDoesNotOpen:
    "The key on this Mac doesn't open your meetings. This happens after a move to a new Mac, or when the database is damaged.",
};

export function RecoveryScreen({ reason }: { reason: LockedReason }) {
  const [typed, setTyped] = useState("");
  const [opening, setOpening] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const dialog = useRef<ContinueDialogHandle>(null);

  async function open(event: FormEvent) {
    event.preventDefault();
    setOpening(true);
    setError(null);
    try {
      await api.unlockVault(typed);
    } catch (e) {
      setError(errorMessage(e));
      setOpening(false);
    }
  }

  function ask() {
    flushSync(() => setAsking(true));
    dialog.current?.open();
  }

  return (
    <VaultScreen title="Enter your recovery key">
      <p>{EXPLANATIONS[reason]}</p>
      <form onSubmit={(event) => void open(event)}>
        <label className="dialog-field">
          Recovery key
          <input
            type="text"
            className="recovery-key-input"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            aria-invalid={error !== null}
            aria-describedby={error === null ? undefined : "recovery-key-error"}
            autoComplete="off"
            autoCorrect="off"
            spellCheck={false}
            autoFocus
          />
        </label>
        {error && (
          <p className="field-error" id="recovery-key-error" role="alert">
            {error}
          </p>
        )}
        <div className="vault-actions">
          <button type="button" className="button subtle" onClick={ask} disabled={opening}>
            Continue without my meetings
          </button>
          <button type="submit" className="button primary" disabled={opening || typed.trim() === ""}>
            Open my meetings
          </button>
        </div>
      </form>
      {asking && <ContinueWithoutMeetingsDialog ref={dialog} onClose={() => setAsking(false)} />}
    </VaultScreen>
  );
}
