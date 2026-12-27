import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type VaultStatus =
  | { state: "opening" }
  | { state: "encrypting" }
  | { state: "ready" }
  | { state: "locked"; reason: "noKey" | "keyDoesNotOpen" }
  | { state: "failed"; message: string };

export interface LockedMeetings {
  name: string;
  date: string;
  sizeBytes: number;
  needsRecoveryKey: boolean;
}

export interface RestoredMeetings {
  meetings: number;
  audioMoved: boolean;
}

export const vaultApi = {
  vaultStatus: () => invoke<VaultStatus>("vault_status"),
  openVault: () => invoke<void>("open_vault"),
  unlockVault: (recoveryKey: string) => invoke<void>("unlock_vault", { recoveryKey }),
  setVaultAside: () => invoke<void>("set_vault_aside"),
  recoveryKeyToSave: () => invoke<string | null>("recovery_key_to_save"),
  confirmRecoveryKeySaved: () => invoke<void>("confirm_recovery_key_saved"),
  showRecoveryKey: () => invoke<string | null>("show_recovery_key"),
  lockedMeetings: () => invoke<LockedMeetings[]>("locked_meetings"),
  restoreLockedMeetings: (name: string, recoveryKey: string | null) =>
    invoke<RestoredMeetings>("restore_locked_meetings", { name, recoveryKey }),
  deleteLockedMeetings: (name: string) => invoke<void>("delete_locked_meetings", { name }),
  onVaultChanged: (handler: (status: VaultStatus) => void) =>
    listen<VaultStatus>("vault:changed", (event) => handler(event.payload)),
};
