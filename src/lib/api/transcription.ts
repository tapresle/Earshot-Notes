import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DownloadFailed, DownloadPhase, DownloadProgress, HuggingFaceSource } from "./models";

export interface TranscriptionOption {
  id: string;
  displayName: string;
  description: string;
  bundled: boolean;
  sizeBytes: number;
  installed: boolean;
  partialBytes: number;
  download: DownloadPhase | null;
  huggingFace: HuggingFaceSource | null;
}

export interface TranscriptionModels {
  models: TranscriptionOption[];
  selectedId: string;
  unavailable: string | null;
}

export const transcriptionApi = {
  transcriptionModels: () => invoke<TranscriptionModels>("transcription_models"),
  selectTranscriptionModel: (modelId: string) => invoke<void>("select_transcription_model", { modelId }),
  downloadTranscriptionModel: (modelId: string) => invoke<void>("download_transcription_model", { modelId }),
  removeTranscriptionModel: (modelId: string) => invoke<void>("remove_transcription_model", { modelId }),
  onTranscriptionDownloadProgress: (handler: (event: DownloadProgress) => void): Promise<UnlistenFn> =>
    listen<DownloadProgress>("transcription:download-progress", (event) => handler(event.payload)),
  onTranscriptionDownloadDone: (handler: (event: { modelId: string }) => void): Promise<UnlistenFn> =>
    listen<{ modelId: string }>("transcription:download-done", (event) => handler(event.payload)),
  onTranscriptionDownloadFailed: (handler: (event: DownloadFailed) => void): Promise<UnlistenFn> =>
    listen<DownloadFailed>("transcription:download-failed", (event) => handler(event.payload)),
};
