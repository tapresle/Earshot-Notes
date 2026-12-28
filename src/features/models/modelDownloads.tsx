import { createContext, type ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage, type AvailableModel, type ImportStep, type ModelRecord } from "../../lib/api";
import { sentence } from "../../lib/sentence";

type ReadyListener = (model: ModelRecord) => void;

export interface ModelDownloads {
  models: AvailableModel[] | null;
  loadError: string | null;
  error: string | null;
  importing: boolean;
  importStep: ImportStep | null;
  importError: string | null;
  refresh: () => void;
  download: (model: AvailableModel) => Promise<void>;
  cancel: () => void;
  importFile: () => Promise<void>;
  cancelImport: () => void;
  onReady: (listener: ReadyListener) => () => void;
  showView: (viewId: string) => () => void;
  markErrorsSeen: () => void;
}

const ModelDownloadsContext = createContext<ModelDownloads | null>(null);

export function ModelDownloadsProvider({ children }: { children: ReactNode }) {
  const [models, setModels] = useState<AvailableModel[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [importStep, setImportStep] = useState<ImportStep | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const readyListeners = useRef(new Set<ReadyListener>());
  const shownViews = useRef(new Set<string>());
  const errorsSeen = useRef(false);
  const latestRefresh = useRef(0);
  const runningImport = useRef<number | null>(null);

  const announceReady = useCallback((model: ModelRecord) => {
    for (const listener of readyListeners.current) listener(model);
  }, []);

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
        announceReady(model);
      }),
      api.onDownloadFailed(({ modelId, message, cancelled }) => {
        if (!cancelled) {
          errorsSeen.current = false;
          setError(sentence(message));
        }
        refresh();
        update(modelId, (m) => ({ ...m, download: null }));
      }),
      api.onImportProgress(({ importId, ...step }) => {
        if (importId === runningImport.current) setImportStep(step);
      }),
    ];
    return () => {
      for (const subscription of subscriptions) subscription.then((stop) => stop()).catch(() => {});
    };
  }, [refresh, announceReady]);

  const download = useCallback(
    async (model: AvailableModel) => {
      setError(null);
      setImportError(null);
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

  const importFile = useCallback(async () => {
    setImportError(null);
    setImporting(true);
    const importId = Date.now();
    runningImport.current = importId;
    try {
      const model = await api.importModel(importId);
      if (!model) return;
      announceReady(model);
      refresh();
    } catch (e) {
      errorsSeen.current = false;
      setImportError(errorMessage(e));
    } finally {
      runningImport.current = null;
      setImportStep(null);
      setImporting(false);
    }
  }, [announceReady, refresh]);

  const cancelImport = useCallback(() => {
    if (runningImport.current === null) return;
    api.cancelImport(runningImport.current).catch((e) => setImportError(errorMessage(e)));
  }, []);

  const onReady = useCallback((listener: ReadyListener) => {
    const listeners = readyListeners.current;
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);

  const showView = useCallback((viewId: string) => {
    const views = shownViews.current;
    views.add(viewId);
    return () => {
      views.delete(viewId);
      if (views.size > 0 || !errorsSeen.current) return;
      queueMicrotask(() => {
        const remounted = views.has(viewId);
        if (remounted) return;
        errorsSeen.current = false;
        setError(null);
        setImportError(null);
      });
    };
  }, []);

  const markErrorsSeen = useCallback(() => {
    errorsSeen.current = true;
  }, []);

  const value = useMemo(
    () => ({
      models,
      loadError,
      error,
      importing,
      importStep,
      importError,
      refresh,
      download,
      cancel,
      importFile,
      cancelImport,
      onReady,
      showView,
      markErrorsSeen,
    }),
    [
      models,
      loadError,
      error,
      importing,
      importStep,
      importError,
      refresh,
      download,
      cancel,
      importFile,
      cancelImport,
      onReady,
      showView,
      markErrorsSeen,
    ],
  );

  return <ModelDownloadsContext.Provider value={value}>{children}</ModelDownloadsContext.Provider>;
}

export function useModelDownloads(): ModelDownloads {
  const downloads = useContext(ModelDownloadsContext);
  if (!downloads) throw new Error("useModelDownloads needs a ModelDownloadsProvider above it");
  return downloads;
}
