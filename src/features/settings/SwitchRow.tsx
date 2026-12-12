import { useEffect, useState } from "react";
import { errorMessage } from "../../lib/api";

export function SwitchRow({
  label,
  help,
  read,
  write,
}: {
  label: string;
  help: string;
  read: () => Promise<boolean>;
  write: (enabled: boolean) => Promise<void>;
}) {
  const [on, setOn] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    read()
      .then(setOn)
      .catch((e) => setError(errorMessage(e)));
  }, [read]);

  async function toggle(enabled: boolean) {
    setError(null);
    try {
      await write(enabled);
      setOn(enabled);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <>
      {on !== null && (
        <label className="settings-row">
          <input type="checkbox" checked={on} onChange={(e) => void toggle(e.target.checked)} />
          {label}
        </label>
      )}
      <p className="settings-help">{help}</p>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
