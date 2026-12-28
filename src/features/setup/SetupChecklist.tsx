import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type ModelRecord, type Permission, type PrivacyPane } from "../../lib/api";
import { useModelDownloads } from "../models/modelDownloads";
import { CONSENT_NOTICE } from "../recording/consent";

export function SetupChecklist({ onOpenSettings, onFinish }: { onOpenSettings: () => void; onFinish: () => void }) {
  const [mic, setMic] = useState<Permission | null>(null);
  const [systemAudio, setSystemAudio] = useState<Permission | null | undefined>(undefined);
  const [askedSystemAudio, setAskedSystemAudio] = useState(false);
  const [model, setModel] = useState<ModelRecord | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const { models, refresh, onReady } = useModelDownloads();
  const verifying = models?.some((m) => m.download?.phase === "verifying") ?? false;

  const loadModel = useCallback(() => {
    api
      .selectedModel()
      .then((m) => setModel(m ?? null))
      .catch((e) => setError(errorMessage(e)));
  }, []);

  useEffect(refresh, [refresh]);

  useEffect(() => {
    const stopListening = onReady(loadModel);
    loadModel();
    return stopListening;
  }, [onReady, loadModel]);

  useEffect(() => {
    api
      .micPermission()
      .then(setMic)
      .catch((e) => setError(errorMessage(e)));
    api
      .systemAudioPermission()
      .then(setSystemAudio)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  async function run(action: () => Promise<unknown>) {
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const openSettings = (pane: PrivacyPane) => () => void run(() => api.openPrivacySettings(pane));

  return (
    <article className="setup">
      <h1>Get set up</h1>
      <p className="settings-help">Everything runs on this Mac. A few things to check before your first meeting:</p>
      <ol className="checklist">
        <li>
          <h2>Microphone</h2>
          {mic === "authorized" && <p className="check-done">Allowed</p>}
          {mic === "notDetermined" && (
            <>
              <p>Needed to transcribe your side of the conversation.</p>
              <button
                type="button"
                className="button primary"
                onClick={() => void run(async () => setMic(await api.requestMicPermission()))}
              >
                Allow microphone
              </button>
            </>
          )}
          {(mic === "denied" || mic === "restricted") && (
            <>
              <p className="field-warning">
                Microphone access is off. Turn on Earshot Notes in Privacy &amp; Security &gt; Microphone.
              </p>
              <button type="button" className="button" onClick={openSettings("microphone")}>
                Open Microphone settings
              </button>
            </>
          )}
        </li>
        <li>
          <h2>The other side of your calls</h2>
          {systemAudio === "authorized" && <p className="check-done">Allowed</p>}
          {(systemAudio === "notDetermined" || (systemAudio === null && !askedSystemAudio)) && (
            <>
              <p>Needed to transcribe the other people in your calls from your Mac's audio.</p>
              <button
                type="button"
                className="button primary"
                onClick={() =>
                  void run(async () => {
                    setSystemAudio(await api.requestSystemAudioPermission());
                    setAskedSystemAudio(true);
                  })
                }
              >
                Allow system audio
              </button>
            </>
          )}
          {(systemAudio === "denied" || systemAudio === "restricted") && (
            <>
              <p className="field-warning">
                System audio recording is off. Turn on Earshot Notes in Privacy &amp; Security &gt; Screen &amp; System Audio
                Recording.
              </p>
              <button type="button" className="button" onClick={openSettings("systemAudio")}>
                Open audio recording settings
              </button>
            </>
          )}
          {systemAudio === null && askedSystemAudio && (
            <>
              <p>
                macOS asked for permission. If you declined, turn on Earshot Notes in Privacy &amp; Security &gt; Screen
                &amp; System Audio Recording.
              </p>
              <button type="button" className="button" onClick={openSettings("systemAudio")}>
                Open audio recording settings
              </button>
            </>
          )}
        </li>
        <li>
          <h2>Summaries and chat</h2>
          {model === undefined ? null : model ? (
            <p className="check-done">Ready, using {model.displayName}</p>
          ) : verifying ? (
            <p role="status">Verifying the download…</p>
          ) : (
            <>
              <p>Summaries and chat need a local AI model, a one-time download of about 3 GB. Transcription works without it.</p>
              <button type="button" className="button" onClick={onOpenSettings}>
                Add a local AI model
              </button>
            </>
          )}
        </li>
        <li>
          <h2>Headphones</h2>
          <p>Use headphones in calls. With speakers, your microphone also picks up the other side.</p>
        </li>
        <li>
          <h2>Recording consent</h2>
          <p>{CONSENT_NOTICE}</p>
        </li>
      </ol>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <button type="button" className="button primary" onClick={() => void run(async () => {
        await api.setSetupComplete(true);
        onFinish();
      })}>
        Finish setup
      </button>
    </article>
  );
}
