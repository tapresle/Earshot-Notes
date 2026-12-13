import { useState } from "react";
import { api, errorMessage, type UpdateCheck } from "../../lib/api";
import { Markdown } from "../summary/Markdown";

export function UpdatesSection() {
  const [checking, setChecking] = useState(false);
  const [found, setFound] = useState<UpdateCheck | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function check() {
    setChecking(true);
    setError(null);
    setFound(null);
    try {
      setFound(await api.checkForUpdate());
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setChecking(false);
    }
  }

  async function openPage(version: string) {
    setError(null);
    try {
      await api.openReleasePage(version);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <section className="settings-section" aria-labelledby="updates-heading">
      <h2 id="updates-heading">Updates</h2>
      <p className="settings-help">
        Checks GitHub for a newer release. Earshot Notes contacts GitHub only when you press the button.
      </p>
      <button type="button" className="button" onClick={() => void check()} disabled={checking}>
        {checking ? "Checking…" : "Check for updates"}
      </button>
      {found && !found.newer && <p role="status">You have the latest version, {found.current}.</p>}
      {found?.newer && (
        <div className="update-card">
          <p role="status">
            Earshot Notes {found.latest} is available. You have {found.current}.
          </p>
          <button type="button" className="button" onClick={() => void openPage(found.latest)}>
            Open download page
          </button>
          {found.notes && <Markdown source={found.notes} />}
        </div>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
