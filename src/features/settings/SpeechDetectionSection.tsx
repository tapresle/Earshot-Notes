import { Fragment, useEffect, useState } from "react";
import { api, errorMessage, type Sensitivity, type Source, type SpeechSensitivity } from "../../lib/api";

const SENSITIVITY_LEVELS: { value: Sensitivity; label: string }[] = [
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
];

const SENSITIVITY_SOURCES: { source: Source; label: string }[] = [
  { source: "me", label: "My voice" },
  { source: "them", label: "Meeting Participants" },
];

export function SpeechDetectionSection() {
  const [levels, setLevels] = useState<SpeechSensitivity | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    api
      .speechSensitivity()
      .then(setLevels)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  async function choose(source: Source, level: Sensitivity) {
    setSaved(false);
    setError(null);
    try {
      await api.setSpeechSensitivity(source, level);
      setLevels((current) => (current ? { ...current, [source]: level } : current));
      setSaved(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <section className="settings-section" aria-labelledby="speech-detection-heading">
      <h2 id="speech-detection-heading">Speech detection</h2>
      <p className="settings-help">
        Raise this if quiet speech is missed. Lower it if background noise is transcribed. Changes apply to the next
        recording.
      </p>
      {levels === null && !error && <p className="empty-hint">Loading…</p>}
      {levels !== null && (
        <div className="settings-grid">
          {SENSITIVITY_SOURCES.map(({ source, label }) => (
            <Fragment key={source}>
              <label htmlFor={`sensitivity-${source}`}>{label}</label>
              <select
                id={`sensitivity-${source}`}
                value={levels[source]}
                onChange={(e) => void choose(source, e.target.value as Sensitivity)}
              >
                {SENSITIVITY_LEVELS.map(({ value, label }) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </Fragment>
          ))}
        </div>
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
