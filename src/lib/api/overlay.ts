import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Source } from "./recording";

export interface RecordingLevel {
  source: Source;
  rms: number;
}

export type StopButtonPlace = "below" | "above";

export interface OverlayHover {
  stopButton: StopButtonPlace | null;
  waveformAt: "top" | "bottom";
}

export const overlayApi = {
  recordingOverlay: () => invoke<boolean>("recording_overlay"),
  setRecordingOverlay: (enabled: boolean) => invoke<void>("set_recording_overlay", { enabled }),
  showMainWindow: () => invoke<void>("show_main_window"),
  stopRecordingFromOverlay: () => invoke<void>("stop_recording_from_overlay"),
  onRecordingLevel: (handler: (level: RecordingLevel) => void): Promise<UnlistenFn> =>
    listen<RecordingLevel>("recording:level", (event) => handler(event.payload)),
  onOverlayHover: (handler: (hover: OverlayHover) => void): Promise<UnlistenFn> =>
    listen<OverlayHover>("overlay:hover", (event) => handler(event.payload)),
};
