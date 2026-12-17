import { invoke } from "@tauri-apps/api/core";

export type Permission = "notDetermined" | "restricted" | "denied" | "authorized";

export type PrivacyPane = "microphone" | "systemAudio" | "accessibility";

export const setupApi = {
  micPermission: () => invoke<Permission>("mic_permission"),
  requestMicPermission: () => invoke<Permission>("request_mic_permission"),
  systemAudioPermission: () => invoke<Permission | null>("system_audio_permission"),
  requestSystemAudioPermission: () => invoke<Permission | null>("request_system_audio_permission"),
  openPrivacySettings: (pane: PrivacyPane) => invoke<void>("open_privacy_settings", { pane }),
  setupComplete: () => invoke<boolean>("setup_complete"),
  setSetupComplete: (complete: boolean) => invoke<void>("set_setup_complete", { complete }),
};
