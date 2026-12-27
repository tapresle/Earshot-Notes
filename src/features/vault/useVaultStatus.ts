import { useEffect, useState } from "react";
import { api, errorMessage, type VaultStatus } from "../../lib/api";

export function useVaultStatus(): VaultStatus {
  const [status, setStatus] = useState<VaultStatus>({ state: "opening" });

  useEffect(() => {
    let changed = false;
    const unlisten = api.onVaultChanged((next) => {
      changed = true;
      setStatus(next);
    });
    unlisten
      .then(() => api.vaultStatus())
      .then((first) => !changed && setStatus(first))
      .catch((error) => !changed && setStatus({ state: "failed", message: errorMessage(error) }));
    return () => {
      changed = true;
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);

  return status;
}
