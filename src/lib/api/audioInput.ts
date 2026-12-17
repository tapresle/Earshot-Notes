import { invoke } from "@tauri-apps/api/core";
import type { Source } from "./recording";

export type Sensitivity = "low" | "normal" | "high";

export interface SpeechSensitivity {
  me: Sensitivity;
  them: Sensitivity;
}

export interface InputDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

export const audioInputApi = {
  inputDevices: () => invoke<InputDevice[]>("input_devices"),
  inputDevice: () => invoke<string | null>("input_device"),
  setInputDevice: (deviceId: string | null) => invoke<void>("set_input_device", { deviceId }),
  speechSensitivity: () => invoke<SpeechSensitivity>("speech_sensitivity"),
  setSpeechSensitivity: (source: Source, level: Sensitivity) =>
    invoke<void>("set_speech_sensitivity", { source, level }),
};
