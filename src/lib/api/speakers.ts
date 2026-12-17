import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DownloadFailed, DownloadPhase, DownloadProgress } from "./models";
import type { TranscriptSegment } from "./recording";

export interface VoiceGrouping {
  enabled: boolean;
  available: boolean;
}

export interface VoiceModelStatus {
  sizeBytes: number;
  installed: boolean;
  partialBytes: number;
  download: DownloadPhase | null;
}

export interface VoiceGroups {
  meetingId: number;
  error: string | null;
}

export type CallApp = "zoom" | "slack";

export interface SpeakerNaming {
  enabled: boolean;
  allowed: boolean;
}

export const speakersApi = {
  speakerNaming: (app: CallApp) => invoke<SpeakerNaming>("speaker_naming", { app }),
  setSpeakerNaming: (app: CallApp, enabled: boolean) => invoke<SpeakerNaming>("set_speaker_naming", { app, enabled }),
  callWindowDetails: (app: CallApp) => invoke<string>("call_window_details", { app }),
  colorSpeakers: () => invoke<boolean>("color_speakers"),
  setColorSpeakers: (enabled: boolean) => invoke<void>("set_color_speakers", { enabled }),
  renameSpeaker: (meetingId: number, from: string, to: string) =>
    invoke<TranscriptSegment[]>("rename_speaker", { meetingId, from, to }),
  groupSpeakers: () => invoke<VoiceGrouping>("group_speakers"),
  setGroupSpeakers: (enabled: boolean) => invoke<VoiceGrouping>("set_group_speakers", { enabled }),
  voiceModelStatus: () => invoke<VoiceModelStatus>("voice_model_status"),
  downloadVoiceModel: () => invoke<void>("download_voice_model"),
  onVoiceDownloadProgress: (handler: (event: DownloadProgress) => void): Promise<UnlistenFn> =>
    listen<DownloadProgress>("voice:download-progress", (event) => handler(event.payload)),
  onVoiceDownloadDone: (handler: (event: { modelId: string }) => void): Promise<UnlistenFn> =>
    listen<{ modelId: string }>("voice:download-done", (event) => handler(event.payload)),
  onVoiceDownloadFailed: (handler: (event: DownloadFailed) => void): Promise<UnlistenFn> =>
    listen<DownloadFailed>("voice:download-failed", (event) => handler(event.payload)),
  onVoiceGroups: (handler: (event: VoiceGroups) => void): Promise<UnlistenFn> =>
    listen<VoiceGroups>("voice:groups", (event) => handler(event.payload)),
};
