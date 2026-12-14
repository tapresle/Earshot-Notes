import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type VoiceGrouping, type VoiceModelStatus } from "../../lib/api";
import { sentence } from "../../lib/sentence";

function megabytes(bytes: number): string {
  return `${Math.round(bytes / 1e6)} MB`;
}

export function VoiceGroupsRow() {
  const [grouping, setGrouping] = useState<VoiceGrouping | null>(null);
  const [model, setModel] = useState<VoiceModelStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    Promise.all([api.groupSpeakers(), api.voiceModelStatus()])
      .then(([nextGrouping, nextModel]) => {
        setGrouping(nextGrouping);
        setModel(nextModel);
      })
      .catch((e) => setError(errorMessage(e)));
  }, []);

  useEffect(load, [load]);

  useEffect(() => {
    const subscriptions = [
      api.onVoiceDownloadProgress((download) => setModel((current) => current && { ...current, download })),
      api.onVoiceDownloadDone(load),
      api.onVoiceDownloadFailed(({ message, cancelled }) => {
        if (!cancelled) setError(sentence(message));
        load();
      }),
    ];
    return () => {
      for (const subscription of subscriptions) subscription.then((stop) => stop()).catch(() => {});
    };
  }, [load]);

  async function download(status: VoiceModelStatus) {
    setError(null);
    try {
      await api.downloadVoiceModel();
      setModel({ ...status, download: { phase: "downloading", received: status.partialBytes, total: status.sizeBytes } });
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function choose(enabled: boolean) {
    setError(null);
    try {
      setGrouping(await api.setGroupSpeakers(enabled));
      if (enabled && model && !model.installed && !model.download) await download(model);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  if (!grouping) return null;
  const progress = model?.download;
  return (
    <div>
      <label className="settings-row">
        <input
          type="checkbox"
          checked={grouping.enabled}
          disabled={!grouping.available}
          onChange={(e) => void choose(e.target.checked)}
        />
        Group speakers by voice <span className="badge">Beta</span>
      </label>
      <p className="settings-help">
        Puts the lines that Zoom or Slack couldn&apos;t name into groups by the sound of each voice. A group gets a
        name when most of its named lines agree, and otherwise Speaker 1, Speaker 2, and so on. To compare voices,
        Earshot Notes keeps a voiceprint of each line on this Mac for one day, and deletes them all when you turn this
        off.
      </p>
      {!grouping.available && (
        <p className="settings-help">Turn on Name speakers in Zoom calls or Name speakers in Slack huddles first.</p>
      )}
      {grouping.enabled &&
        model &&
        !model.installed &&
        (progress?.phase === "downloading" ? (
          <div className="download-progress settings-download">
            <progress value={progress.received} max={progress.total} aria-label="Downloading the voice model" />
            <span>
              {megabytes(progress.received)} of {megabytes(progress.total)} (
              {Math.floor((progress.received / progress.total) * 100)}%)
            </span>
          </div>
        ) : progress?.phase === "verifying" ? (
          <p role="status" className="download-status settings-download">
            Verifying the download…
          </p>
        ) : (
          <>
            <p className="field-warning">Speakers aren&apos;t grouped until the voice model is downloaded.</p>
            <div className="settings-row settings-actions">
              <button type="button" className="button" onClick={() => void download(model)}>
                Download the voice model ({megabytes(model.sizeBytes)})
              </button>
            </div>
          </>
        ))}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
