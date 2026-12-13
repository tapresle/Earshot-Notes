import { useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  errorMessage,
  isCommandError,
  type InstalledModels,
  type KeepLoaded,
  type InstalledModel as InstalledModelInfo,
  type ModelRecord,
} from "../../lib/api";
import { ModelOrigin } from "../models/ModelOrigin";
import { ModelSetup } from "../models/ModelSetup";
import { useModelDownloads } from "../models/modelDownloads";
import { gigabytes } from "./sizes";

export function LocalModelSection() {
  const [installed, setInstalled] = useState<InstalledModels | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { refresh: refreshAvailable } = useModelDownloads();

  const load = useCallback(() => {
    api
      .installedModels()
      .then(setInstalled)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  useEffect(load, [load]);

  async function select(model: ModelRecord) {
    setError(null);
    try {
      await api.selectModel(model.id);
      setInstalled((current) => current && { ...current, selectedId: model.id });
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <section className="settings-section" aria-labelledby="local-model-heading">
      <h2 id="local-model-heading">Local AI model</h2>
      {installed && installed.models.length > 0 && (
        <fieldset className="model-choices">
          <legend className="settings-help">Summaries and chat use the selected model.</legend>
          {installed.models.map((model) => (
            <InstalledModel
              key={model.id}
              model={model}
              selected={installed.selectedId === model.id}
              onSelect={() => void select(model)}
              onRemoved={() => {
                load();
                refreshAvailable();
              }}
              onError={setError}
            />
          ))}
        </fieldset>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      {installed && installed.models.length > 0 && <KeepLoadedRow />}
      <ModelSetup onReady={load} />
    </section>
  );
}

const KEEP_LOADED_CHOICES: { value: KeepLoaded; label: string }[] = [
  { value: "never", label: "Never" },
  { value: "fiveMinutes", label: "5 minutes" },
  { value: "fifteenMinutes", label: "15 minutes" },
  { value: "always", label: "Always" },
];

function KeepLoadedRow() {
  const [keep, setKeep] = useState<KeepLoaded | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    api
      .keepModelLoaded()
      .then(setKeep)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  async function choose(value: KeepLoaded) {
    setSaved(false);
    setError(null);
    try {
      await api.setKeepModelLoaded(value);
      setKeep(value);
      setSaved(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <>
      {keep !== null && (
        <div className="settings-row">
          <label htmlFor="keep-loaded">Keep the model loaded</label>
          <select id="keep-loaded" value={keep} onChange={(e) => void choose(e.target.value as KeepLoaded)}>
            {KEEP_LOADED_CHOICES.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </div>
      )}
      <p className="settings-help">
        Loading the model takes a few seconds. Keeping it loaded after a summary or answer lets the next one start
        sooner, but holds its memory until the time is up.
      </p>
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
    </>
  );
}

function InstalledModel({
  model,
  selected,
  onSelect,
  onRemoved,
  onError,
}: {
  model: InstalledModelInfo;
  selected: boolean;
  onSelect: () => void;
  onRemoved: () => void;
  onError: (message: string | null) => void;
}) {
  const [confirming, setConfirming] = useState(false);
  const [removing, setRemoving] = useState(false);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const removeRef = useRef<HTMLButtonElement>(null);
  const opened = useRef(false);

  useEffect(() => {
    if (confirming) {
      opened.current = true;
      cancelRef.current?.focus();
    } else if (opened.current) {
      removeRef.current?.focus();
    }
  }, [confirming]);

  async function remove() {
    onError(null);
    setRemoving(true);
    try {
      await api.removeModel(model.id);
      onRemoved();
    } catch (e) {
      if (isCommandError(e) && e.kind === "notFound") {
        onRemoved();
        return;
      }
      onError(errorMessage(e));
      setRemoving(false);
      setConfirming(false);
    }
  }

  return (
    <div className={selected ? "installed-model selected" : "installed-model"}>
      <label className="model-choice">
        <input type="radio" name="local-model" className="sr-only" checked={selected} onChange={onSelect} />
        <span>
          <span className="model-choice-name">
            <strong>{model.displayName}</strong>
            {selected && (
              <span className="badge" aria-hidden="true">
                Selected
              </span>
            )}
          </span>
          <span className="model-details">
            {gigabytes(model.sizeBytes)} · {model.source === "download" ? "Downloaded" : "Imported"}
            {model.version && !model.huggingFace ? ` · ${model.version}` : ""}
          </span>
        </span>
      </label>
      {confirming ? (
        <div className="model-remove-confirm" role="group" aria-label={`Remove ${model.displayName}`}>
          <span>
            Delete it and free {gigabytes(model.sizeBytes)}? You can {model.source === "download" ? "download" : "import"}{" "}
            it again later.
          </span>
          <button type="button" className="button danger" onClick={() => void remove()} disabled={removing}>
            {removing ? "Removing…" : "Remove"}
          </button>
          <button
            type="button"
            className="button subtle"
            ref={cancelRef}
            onClick={() => setConfirming(false)}
            disabled={removing}
          >
            Cancel
          </button>
        </div>
      ) : (
        <button
          type="button"
          className="link-button"
          ref={removeRef}
          onClick={() => setConfirming(true)}
          aria-label={`Remove ${model.displayName}`}
        >
          Remove
        </button>
      )}
      {model.huggingFace && (
        <ModelOrigin
          modelId={model.id}
          displayName={model.displayName}
          source={model.huggingFace}
          onError={onError}
        />
      )}
    </div>
  );
}
