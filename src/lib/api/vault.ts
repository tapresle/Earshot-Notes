import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type VaultStatus =
  | { state: "opening" }
  | { state: "encrypting" }
  | { state: "ready" }
  | { state: "locked"; reason: "noKey" | "keyDoesNotOpen" }
  | { state: "failed"; message: string };

export const vaultApi = {
  vaultStatus: () => invoke<VaultStatus>("vault_status"),
  openVault: () => invoke<void>("open_vault"),
  unlockVault: (recoveryKey: string) => invoke<void>("unlock_vault", { recoveryKey }),
  setVaultAside: () => invoke<void>("set_vault_aside"),
  recoveryKeyToSave: () => invoke<string | null>("recovery_key_to_save"),
  confirmRecoveryKeySaved: () => invoke<void>("confirm_recovery_key_saved"),
  showRecoveryKey: () => invoke<string | null>("show_recovery_key"),
  onVaultChanged: (handler: (status: VaultStatus) => void) =>
    listen<VaultStatus>("vault:changed", (event) => handler(event.payload)),
};
