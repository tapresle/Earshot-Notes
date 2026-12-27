import { useCallback, useEffect, useState } from "react";
import { api } from "../../lib/api";

export function useRecoveryKeyToSave() {
  const [toSave, setToSave] = useState<string | null | undefined>(undefined);

  useEffect(() => {
    let current = true;
    api
      .recoveryKeyToSave()
      .catch((error) => {
        console.error("couldn't read the recovery key", error);
        return null;
      })
      .then((key) => current && setToSave(key));
    return () => {
      current = false;
    };
  }, []);

  return { toSave, saved: useCallback(() => setToSave(null), []) };
}
