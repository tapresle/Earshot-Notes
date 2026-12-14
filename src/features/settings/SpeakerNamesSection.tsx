import { useEffect, useRef, useState } from "react";
import { api, errorMessage, type CallApp, type SpeakerNaming } from "../../lib/api";
import { SwitchRow } from "./SwitchRow";
import { VoiceGroupsRow } from "./VoiceGroupsRow";

const APPS: CallApp[] = ["zoom", "slack"];

const CALLS: Record<CallApp, { name: string; setting: string; help: string; details: string }> = {
  zoom: {
    name: "Zoom",
    setting: "Name speakers in Zoom calls",
    help: "Reads who is speaking from the Zoom desktop app.",
    details: "the layout of Zoom's meeting window with names, the meeting topic, and chat",
  },
  slack: {
    name: "Slack",
    setting: "Name speakers in Slack huddles",
    help: "Reads who is speaking from the Slack desktop app. While you record a huddle, Earshot Notes turns on the accessibility data of Slack, and turns it off when the recording stops.",
    details: "the layout of Slack's huddle window with names, Slack IDs, and messages",
  },
};

type Naming = Record<CallApp, SpeakerNaming>;

export function SpeakerNamesSection() {
  const [state, setState] = useState<Naming | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    const check = () => {
      Promise.all([api.speakerNaming("zoom"), api.speakerNaming("slack")])
        .then(([zoom, slack]) => {
          if (current) setState({ zoom, slack });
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

  async function choose(app: CallApp, enabled: boolean) {
    setError(null);
    try {
      const value = await api.setSpeakerNaming(app, enabled);
      setState((previous) => {
        if (!previous) return previous;
        const next = { ...previous, [app]: value };
        for (const other of APPS) next[other] = { ...next[other], allowed: value.allowed };
        return next;
      });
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

  const waiting = state ? APPS.filter((app) => state[app].enabled && !state[app].allowed) : [];
  const [firstWaiting] = waiting;

  return (
    <section className="settings-section" aria-labelledby="speaker-names-heading">
      <h2 id="speaker-names-heading">Speaker names</h2>
      <p className="settings-help">
        Puts names on lines from Meeting Participants. Lines where Earshot Notes isn't sure keep Meeting Participants.
        Names stay on this Mac. This needs Accessibility access, which lets Earshot Notes read the windows of other
        apps.
      </p>
      {state &&
        APPS.map((app) => (
          <div key={app}>
            <label className="settings-row">
              <input type="checkbox" checked={state[app].enabled} onChange={(e) => void choose(app, e.target.checked)} />
              {CALLS[app].setting} <span className="badge">Beta</span>
            </label>
            <p className="settings-help">{CALLS[app].help}</p>
            {state[app].enabled && <WindowDetails app={app} />}
          </div>
        ))}
      {firstWaiting !== undefined && (
        <>
          <p className="field-warning">
            Earshot Notes isn't allowed to read {waiting.map((app) => CALLS[app].name).join(" or ")} yet, so lines keep
            Meeting Participants. Allow it in System Settings &gt; Privacy &amp; Security &gt; Accessibility.
          </p>
          <div className="settings-row settings-actions">
            <button type="button" className="button" onClick={() => void choose(firstWaiting, true)}>
              Allow
            </button>
            <button type="button" className="link-button" onClick={() => void openSettings()}>
              Open System Settings
            </button>
          </div>
        </>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      {state && <VoiceGroupsRow key={String(state.zoom.enabled || state.slack.enabled)} />}
      <SwitchRow
        label="Color code speakers in the transcript"
        help="Gives each speaker name in the transcript a different color, in the order in which they first speak. Me and Meeting Participants keep their colors."
        read={api.colorSpeakers}
        write={api.setColorSpeakers}
      />
    </section>
  );
}

function WindowDetails({ app }: { app: CallApp }) {
  const { name, details: described } = CALLS[app];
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
      setDetails(await api.callWindowDetails(app));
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
          {loading ? `Reading ${name}…` : `Copy ${name} window details`}
        </button>
      </div>
      <p className="settings-help">
        For bug reports. Shows {described} replaced by placeholders. You see the text before you copy it, and Earshot
        Notes sends nothing.
      </p>
      {error && !details && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <dialog
        ref={dialog}
        className="confirm-dialog details-dialog"
        aria-labelledby={`${app}-details-title`}
        aria-describedby={`${app}-details-help`}
        onClose={() => setDetails(null)}
      >
        <h2 id={`${app}-details-title`}>{name} window details</h2>
        <p id={`${app}-details-help`}>
          Check the text, then copy it into your bug report. The same placeholder, such as Text 1, means the same text.
        </p>
        <pre className="window-details" tabIndex={0} aria-label={`${name} window details`}>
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
