import { createContext, type ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage, type AvailableModel, type ModelRecord } from "../../lib/api";
import { sentence } from "../../lib/sentence";

type ReadyListener = (model: ModelRecord) => void;

export interface ModelDownloads {
  models: AvailableModel[] | null;
  loadError: string | null;
  error: string | null;
  refresh: () => void;
  download: (model: AvailableModel) => Promise<void>;
  cancel: () => void;
  onReady: (listener: ReadyListener) => () => void;
  showView: () => () => void;
}

const ModelDownloadsContext = createContext<ModelDownloads | null>(null);

export function ModelDownloadsProvider({ children }: { children: ReactNode }) {
  const [models, setModels] = useState<AvailableModel[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const readyListeners = useRef(new Set<ReadyListener>());
  const shownViews = useRef(0);
  const latestRefresh = useRef(0);

  const refresh = useCallback(() => {
    const current = ++latestRefresh.current;
    api.availableModels().then(
      (list) => {
        if (current !== latestRefresh.current) return;
        setModels(list);
        setLoadError(null);
      },
      (e) => {
        if (current !== latestRefresh.current) return;
        setLoadError(errorMessage(e));
      },
    );
  }, []);

  useEffect(() => {
    const update = (id: string, change: (model: AvailableModel) => AvailableModel) =>
      setModels((list) => list?.map((m) => (m.id === id ? change(m) : m)) ?? list);
    const subscriptions = [
      api.onDownloadProgress(({ modelId, ...download }) => update(modelId, (m) => ({ ...m, download }))),
      api.onDownloadDone(({ model }) => {
        refresh();
        for (const listener of readyListeners.current) listener(model);
      }),
      api.onDownloadFailed(({ modelId, message, cancelled }) => {
        if (!cancelled) setError(sentence(message));
        refresh();
        update(modelId, (m) => ({ ...m, download: null }));
      }),
    ];
    return () => {
      for (const subscription of subscriptions) subscription.then((stop) => stop()).catch(() => {});
    };
  }, [refresh]);

  const download = useCallback(
    async (model: AvailableModel) => {
      setError(null);
      try {
        await api.downloadModel(model.id);
        refresh();
        setModels(
          (list) =>
            list?.map((m) =>
              m.id === model.id
                ? { ...m, download: { phase: "downloading", received: m.partialBytes, total: m.sizeBytes } }
                : m,
            ) ?? list,
        );
      } catch (e) {
        setError(errorMessage(e));
      }
    },
    [refresh],
  );

  const cancel = useCallback(() => {
    api.cancelDownload().catch((e) => setError(errorMessage(e)));
  }, []);

  const onReady = useCallback((listener: ReadyListener) => {
    const listeners = readyListeners.current;
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);

  const showView = useCallback(() => {
    shownViews.current += 1;
    return () => {
      shownViews.current -= 1;
      if (shownViews.current === 0) setError(null);
    };
  }, []);

  const value = useMemo(
    () => ({ models, loadError, error, refresh, download, cancel, onReady, showView }),
    [models, loadError, error, refresh, download, cancel, onReady, showView],
  );

  return <ModelDownloadsContext.Provider value={value}>{children}</ModelDownloadsContext.Provider>;
}

export function useModelDownloads(): ModelDownloads {
  const downloads = useContext(ModelDownloadsContext);
  if (!downloads) throw new Error("useModelDownloads needs a ModelDownloadsProvider above it");
  return downloads;
}
