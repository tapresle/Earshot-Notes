import { useEffect, useId, useLayoutEffect, useState } from "react";
import { type AvailableModel, type ModelRecord } from "../../lib/api";
import { ImportProgress } from "./ImportProgress";
import { ModelOrigin } from "./ModelOrigin";
import { gigabytes } from "./gigabytes";
import { useModelDownloads } from "./modelDownloads";

export function ModelSetup({ shown = true, onReady }: { shown?: boolean; onReady: (model: ModelRecord) => void }) {
  const {
    models,
    loadError,
    error: downloadError,
    importing,
    importStep,
    importError,
    refresh,
    download,
    cancel,
    importFile,
    cancelImport,
    onReady: onDownloadReady,
    showView,
    markErrorsSeen,
  } = useModelDownloads();
  const [error, setError] = useState<string | null>(null);

  const viewId = useId();

  useLayoutEffect(() => showView(viewId), [showView, viewId]);

  useEffect(() => {
    if (shown && (downloadError ?? importError)) markErrorsSeen();
  }, [shown, downloadError, importError, markErrorsSeen]);

  useEffect(refresh, [refresh]);

  useEffect(() => onDownloadReady(onReady), [onDownloadReady, onReady]);

  return (
    <div className="model-setup">
      <h2>Add a local AI model</h2>
      <p>
        Summaries and chat run on this Mac with a local AI model, so nothing leaves your computer. The model downloads
        once from Hugging Face and is checked against its published fingerprint before it's used.
      </p>
      {loadError && (
        <p className="field-error" role="alert">
          {loadError}
        </p>
      )}
      {models?.map((model) => (
        <ModelCard
          key={model.id}
          model={model}
          onDownload={() => {
            setError(null);
            void download(model);
          }}
          onCancel={cancel}
          onError={setError}
        />
      ))}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      {importError && (
        <p className="field-error" role="alert">
          {importError}
        </p>
      )}
      {downloadError && (
        <p className="field-error" role="alert">
          {downloadError}
        </p>
      )}
      <p className="model-import">
        Already have a GGUF file?{" "}
        <button
          type="button"
          className="link-button"
          onClick={() => {
            setError(null);
            void importFile();
          }}
          disabled={importing}
        >
          {importing ? "Importing…" : "Import model file"}
        </button>
      </p>
      {importStep && <ImportProgress step={importStep} onCancel={cancelImport} />}
    </div>
  );
}

function ModelCard({
  model,
  onDownload,
  onCancel,
  onError,
}: {
  model: AvailableModel;
  onDownload: () => void;
  onCancel: () => void;
  onError: (message: string) => void;
}) {
  const { download } = model;
  const nameId = useId();
  return (
    <div className="model-card" role="group" aria-labelledby={nameId}>
      <div className="model-card-header">
        <strong id={nameId}>{model.displayName}</strong>
        {model.recommended && <span className="badge">Recommended</span>}
        <span className="model-size">{gigabytes(model.sizeBytes)}</span>
      </div>
      <p className="model-description">{model.description}</p>
      <ModelOrigin modelId={model.id} displayName={model.displayName} source={model.huggingFace} onError={onError} />
      {download?.phase === "downloading" ? (
        <div className="download-progress">
          <progress
            value={download.received}
            max={download.total}
            aria-label={`Downloading ${model.displayName}`}
          />
          <span role="status">
            {gigabytes(download.received)} of {gigabytes(download.total)} (
            {Math.floor((download.received / download.total) * 100)}%)
          </span>
          <button type="button" className="button subtle" onClick={onCancel}>
            Cancel
          </button>
        </div>
      ) : download?.phase === "verifying" ? (
        <p role="status" className="download-status">
          Verifying the download…
        </p>
      ) : model.installed ? (
        <p className="download-status">Installed</p>
      ) : (
        <button type="button" className="button primary" onClick={onDownload}>
          {model.partialBytes > 0
            ? `Resume download (${(model.partialBytes / 1e9).toFixed(1)} of ${gigabytes(model.sizeBytes)})`
            : `Download (${gigabytes(model.sizeBytes)})`}
        </button>
      )}
    </div>
  );
}
