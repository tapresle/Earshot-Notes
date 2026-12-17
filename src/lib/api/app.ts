import { invoke } from "@tauri-apps/api/core";

export interface UpdateCheck {
  current: string;
  latest: string;
  newer: boolean;
  notes: string;
}

export interface LaunchAtLogin {
  enabled: boolean;
  needsApproval: boolean;
  available: boolean;
}

export const appApi = {
  launchAtLogin: () => invoke<LaunchAtLogin>("launch_at_login"),
  setLaunchAtLogin: (enabled: boolean) => invoke<LaunchAtLogin>("set_launch_at_login", { enabled }),
  checkForUpdate: () => invoke<UpdateCheck>("check_for_update"),
  openReleasePage: (version: string) => invoke<void>("open_release_page", { version }),
};
