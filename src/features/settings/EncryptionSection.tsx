import { useState } from "react";
import { api, errorMessage } from "../../lib/api";
import { RecoveryKey } from "../vault/RecoveryKey";

export function EncryptionSection() {
  const [recoveryKey, setRecoveryKey] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function show() {
    setAsking(true);
    setError(null);
    try {
      setRecoveryKey(await api.showRecoveryKey());
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setAsking(false);
    }
  }

  return (
    <section className="settings-section" aria-labelledby="encryption-heading">
      <h2 id="encryption-heading">Encryption</h2>
      <p className="settings-help">
        Your meetings are encrypted on this Mac. To open them on a new Mac, you need your recovery key. Kept audio
        recordings aren't encrypted.
      </p>
      {recoveryKey === null ? (
        <div className="settings-row">
          <button type="button" className="button" onClick={() => void show()} disabled={asking}>
            Show recovery key
          </button>
        </div>
      ) : (
        <>
          <RecoveryKey value={recoveryKey} />
          <div className="settings-row">
            <button type="button" className="button" onClick={() => setRecoveryKey(null)}>
              Hide
            </button>
          </div>
        </>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
