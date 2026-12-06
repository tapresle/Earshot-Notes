import { useEffect, useRef, useState } from "react";
import { api, errorMessage, type ZoomSpeakers } from "../../lib/api";

export function SpeakerNamesSection() {
  const [state, setState] = useState<ZoomSpeakers | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    const check = () => {
      api
        .zoomSpeakers()
        .then((value) => {
          if (current) setState(value);
        })
        .catch((e) => {
          if (current) setError(errorMessage(e));
        });
    };
    check();
    window.addEventListener("focus", check);
    return () => {
      current = false;
      window.removeEventListener("focus", check);
    };
  }, []);

  async function choose(enabled: boolean) {
    setError(null);
    try {
      setState(await api.setZoomSpeakers(enabled));
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function openSettings() {
    setError(null);
    try {
      await api.openPrivacySettings("accessibility");
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <section className="settings-section" aria-labelledby="speaker-names-heading">
      <h2 id="speaker-names-heading">Speaker names</h2>
      {state && (
        <label className="settings-row">
          <input type="checkbox" checked={state.enabled} onChange={(e) => void choose(e.target.checked)} />
          Name speakers in Zoom calls <span className="badge">Beta</span>
        </label>
      )}
      <p className="settings-help">
        Reads who is speaking from the Zoom desktop app and puts their name on lines from Meeting Participants.
        Lines where Earshot Notes isn't sure keep Meeting Participants. Names stay on this Mac. This needs
        Accessibility access, which lets Earshot Notes read the windows of other apps.
      </p>
      {state?.enabled && !state.allowed && (
        <>
          <p className="field-warning">
            Earshot Notes isn't allowed to read Zoom yet, so lines keep Meeting Participants. Allow it in System
            Settings &gt; Privacy &amp; Security &gt; Accessibility.
          </p>
          <div className="settings-row settings-actions">
            <button type="button" className="button" onClick={() => void choose(true)}>
              Allow
            </button>
            <button type="button" className="link-button" onClick={() => void openSettings()}>
              Open System Settings
            </button>
          </div>
        </>
      )}
      {state?.enabled && <WindowDetails />}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

function WindowDetails() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [details, setDetails] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  async function show() {
    setLoading(true);
    setError(null);
    setCopied(false);
    try {
      setDetails(await api.zoomWindowDetails());
      dialog.current?.showModal();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }

  async function copy() {
    if (details === null) return;
    setError(null);
    try {
      await navigator.clipboard.writeText(details);
      setCopied(true);
    } catch {
      setError("Earshot Notes couldn't copy the details. Select the text, then press Command-C.");
    }
  }

  return (
    <>
      <div className="settings-row">
        <button type="button" className="button" onClick={() => void show()} disabled={loading}>
          {loading ? "Reading Zoom…" : "Copy Zoom window details"}
        </button>
      </div>
      <p className="settings-help">
        For bug reports. Shows the layout of Zoom's meeting window with names, the meeting topic, and chat replaced by
        placeholders. You see the text before you copy it, and Earshot Notes sends nothing.
      </p>
      {error && !details && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <dialog
        ref={dialog}
        className="confirm-dialog details-dialog"
        aria-labelledby="zoom-details-title"
        aria-describedby="zoom-details-help"
        onClose={() => setDetails(null)}
      >
        <h2 id="zoom-details-title">Zoom window details</h2>
        <p id="zoom-details-help">
          Check the text, then copy it into your bug report. The same placeholder, such as Text 1, means the same text.
        </p>
        <pre className="window-details" tabIndex={0} aria-label="Zoom window details">
          {details}
        </pre>
        {copied && (
          <p className="settings-saved" role="status">
            Copied
          </p>
        )}
        {error && details && (
          <p className="field-error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" className="button" onClick={() => dialog.current?.close()}>
            Close
          </button>
          <button type="button" className="button primary" onClick={() => void copy()}>
            Copy
          </button>
        </div>
      </dialog>
    </>
  );
}
