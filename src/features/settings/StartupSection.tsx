import { useEffect, useState } from "react";
import { api, errorMessage, type LaunchAtLogin } from "../../lib/api";

export function StartupSection() {
  const [state, setState] = useState<LaunchAtLogin | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .launchAtLogin()
      .then(setState)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  async function toggle(enabled: boolean) {
    setError(null);
    try {
      setState(await api.setLaunchAtLogin(enabled));
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <section className="settings-section" aria-labelledby="startup-heading">
      <h2 id="startup-heading">Startup</h2>
      {state && (
        <label className="settings-row">
          <input
            type="checkbox"
            checked={state.enabled}
            disabled={!state.available}
            onChange={(e) => void toggle(e.target.checked)}
          />
          Open at login
        </label>
      )}
      <p className="settings-help">
        Opens Earshot Notes in the menu bar when you log in. Closing the window keeps it running there.
      </p>
      {state && !state.available && (
        <p className="field-warning">Opening at login isn't available on this system.</p>
      )}
      {state?.needsApproval && (
        <p className="field-warning">
          Allow Earshot Notes in System Settings &gt; General &gt; Login Items to finish turning this on.
        </p>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
