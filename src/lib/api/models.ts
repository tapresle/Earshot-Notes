import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type KeepLoaded = "never" | "fiveMinutes" | "fifteenMinutes" | "always";

export interface ModelRecord {
  id: string;
  displayName: string;
  filePath: string;
  sizeBytes: number;
  sha256: string;
  source: "import" | "download";
  sourceUrl: string | null;
  version: string | null;
  minRuntime: string | null;
  addedAt: number;
}

export interface HuggingFaceSource {
  repo: string;
  quantization: string;
  revision: string;
  variant?: string | null;
}

export type DownloadPhase = { phase: "downloading"; received: number; total: number } | { phase: "verifying" };

export interface AvailableModel {
  id: string;
  displayName: string;
  description: string;
  fileName: string;
  sizeBytes: number;
  huggingFace: HuggingFaceSource;
  recommended: boolean;
  installed: boolean;
  partialBytes: number;
  download: DownloadPhase | null;
}

export type DownloadProgress = DownloadPhase & { modelId: string };

export type ImportStep = { step: "waiting" } | { step: "checking" | "copying"; done: number; total: number };

export type ImportProgress = ImportStep & { importId: number };

export interface DownloadFailed {
  modelId: string;
  message: string;
  cancelled: boolean;
}

export type InstalledModel = ModelRecord & {
  huggingFace: HuggingFaceSource | null;
};

export interface InstalledModels {
  models: InstalledModel[];
  selectedId: string | null;
}

export const modelsApi = {
  selectedModel: () => invoke<ModelRecord | null>("selected_model"),
  availableModels: () => invoke<AvailableModel[]>("available_models"),
  downloadModel: (modelId: string) => invoke<void>("download_model", { modelId }),
  cancelDownload: () => invoke<boolean>("cancel_download"),
  onDownloadProgress: (handler: (event: DownloadProgress) => void): Promise<UnlistenFn> =>
    listen<DownloadProgress>("model:download-progress", (event) => handler(event.payload)),
  onDownloadDone: (handler: (event: { model: ModelRecord }) => void): Promise<UnlistenFn> =>
    listen<{ model: ModelRecord }>("model:download-done", (event) => handler(event.payload)),
  onDownloadFailed: (handler: (event: DownloadFailed) => void): Promise<UnlistenFn> =>
    listen<DownloadFailed>("model:download-failed", (event) => handler(event.payload)),
  importModel: (importId: number) => invoke<ModelRecord | null>("import_model", { importId }),
  cancelImport: (importId: number) => invoke<boolean>("cancel_import", { importId }),
  onImportProgress: (handler: (event: ImportProgress) => void): Promise<UnlistenFn> =>
    listen<ImportProgress>("model:import-progress", (event) => handler(event.payload)),
  installedModels: () => invoke<InstalledModels>("installed_models"),
  selectModel: (modelId: string) => invoke<void>("select_model", { modelId }),
  keepModelLoaded: () => invoke<KeepLoaded>("keep_model_loaded"),
  setKeepModelLoaded: (keep: KeepLoaded) => invoke<void>("set_keep_model_loaded", { keep }),
  openModelPage: (modelId: string) => invoke<void>("open_model_page", { modelId }),
  removeModel: (modelId: string) => invoke<void>("remove_model", { modelId }),
};
