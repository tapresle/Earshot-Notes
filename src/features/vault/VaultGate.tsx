import type { ReactNode } from "react";
import { api } from "../../lib/api";
import { sentence } from "../../lib/sentence";
import { RecoveryKeyMessage } from "./RecoveryKeyMessage";
import { RecoveryScreen } from "./RecoveryScreen";
import { VaultScreen } from "./VaultScreen";
import { useRecoveryKeyToSave } from "./useRecoveryKeyToSave";
import { useVaultStatus } from "./useVaultStatus";

export function VaultGate({ children }: { children: ReactNode }) {
  const status = useVaultStatus();
  switch (status.state) {
    case "opening":
      return <Opening />;
    case "encrypting":
      return (
        <VaultScreen title="Encrypting your meetings">
          <p role="status">
            This happens one time and usually takes a few seconds. If Earshot Notes closes, your meetings stay safe, and
            it tries again the next time that you open it.
          </p>
        </VaultScreen>
      );
    case "failed":
      return (
        <VaultScreen title="Your meetings couldn't be opened">
          <p role="alert">{sentence(status.message)}</p>
          <p>Earshot Notes didn't delete anything.</p>
          <div className="vault-actions">
            <button type="button" className="button primary" onClick={() => void api.openVault()}>
              Try again
            </button>
          </div>
        </VaultScreen>
      );
    case "locked":
      return <RecoveryScreen reason={status.reason} />;
    case "ready":
      return <AfterRecoveryKey>{children}</AfterRecoveryKey>;
  }
}

function Opening() {
  return (
    <main className="vault-screen">
      <p className="vault-opening" role="status">
        Opening your meetings…
      </p>
    </main>
  );
}

function AfterRecoveryKey({ children }: { children: ReactNode }) {
  const { toSave, saved } = useRecoveryKeyToSave();
  if (toSave === undefined) return <Opening />;
  if (toSave === null) return children;
  return <RecoveryKeyMessage recoveryKey={toSave} onSaved={saved} />;
}
