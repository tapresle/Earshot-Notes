import { useState } from "react";
import { api, errorMessage } from "../../lib/api";
import { RecoveryKey } from "./RecoveryKey";
import { VaultScreen } from "./VaultScreen";

export function RecoveryKeyMessage({ recoveryKey, onSaved }: { recoveryKey: string; onSaved: () => void }) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function confirm() {
    setSaving(true);
    setError(null);
    try {
      await api.confirmRecoveryKeySaved();
      onSaved();
    } catch (e) {
      setError(errorMessage(e));
      setSaving(false);
    }
  }

  return (
    <VaultScreen title="Save your recovery key">
      <p>
        Earshot Notes encrypts your meetings, so other programs can't open them. This Mac keeps the key for you, and you
        don't need to type it.
      </p>
      <p>
        If you move to a new Mac, or this Mac loses the key, only this recovery key opens your meetings. Nobody can get it
        back for you. Save it somewhere safe, such as a password manager.
      </p>
      <RecoveryKey value={recoveryKey} />
      <p className="settings-help">You can see it again in Settings.</p>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="vault-actions">
        <button type="button" className="button primary" onClick={() => void confirm()} disabled={saving}>
          OK
        </button>
      </div>
    </VaultScreen>
  );
}
