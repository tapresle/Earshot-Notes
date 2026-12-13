import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type InputDevice } from "../../lib/api";

const DEFAULT = "";

export function MicrophoneSection() {
  const [devices, setDevices] = useState<InputDevice[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  const load = useCallback(() => {
    Promise.all([api.inputDevices(), api.inputDevice()])
      .then(([list, current]) => {
        setDevices(list);
        setChosen(current ?? null);
        setError(null);
      })
      .catch((e) => setError(errorMessage(e)));
  }, []);

  useEffect(load, [load]);

  async function choose(value: string) {
    const deviceId = value === DEFAULT ? null : value;
    setSaved(false);
    try {
      await api.setInputDevice(deviceId);
      setChosen(deviceId);
      setSaved(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const systemDefault = devices?.find((d) => d.isDefault);
  const missing = chosen !== null && devices !== null && !devices.some((d) => d.id === chosen);

  return (
    <section className="settings-section" aria-labelledby="microphone-heading">
      <h2 id="microphone-heading">Microphone</h2>
      <p className="settings-help">Used for your side of the conversation. Changes apply to the next recording.</p>
      {devices === null && !error && <p className="empty-hint">Looking for microphones…</p>}
      {devices !== null && (
        <div className="settings-row">
          <label htmlFor="microphone">Record from</label>
          <select id="microphone" value={chosen ?? DEFAULT} onChange={(e) => void choose(e.target.value)}>
            <option value={DEFAULT}>
              System default{systemDefault ? ` (${systemDefault.name})` : ""}
            </option>
            {devices.map((device) => (
              <option key={device.id} value={device.id}>
                {device.name}
              </option>
            ))}
            {missing && <option value={chosen}>Previously chosen microphone (not connected)</option>}
          </select>
          <button type="button" className="button subtle" onClick={load}>
            Refresh
          </button>
        </div>
      )}
      {missing && (
        <p className="field-warning">That microphone isn't connected. Recordings use the system default until it is.</p>
      )}
      {saved && (
        <p className="settings-saved" role="status">
          Saved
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
