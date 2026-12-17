import { invoke } from "@tauri-apps/api/core";

export const recordingsApi = {
  keepAudio: () => invoke<boolean>("keep_audio"),
  setKeepAudio: (enabled: boolean) => invoke<void>("set_keep_audio", { enabled }),
  recordingsSize: () => invoke<number>("recordings_size"),
  deleteAllRecordings: () => invoke<number>("delete_all_recordings"),
  showRecordings: () => invoke<void>("show_recordings"),
};
