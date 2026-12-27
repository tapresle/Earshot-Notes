import { invoke } from "@tauri-apps/api/core";

export interface AiSetup {
  program: string;
  argument: string;
  prompt: string;
  jsonConfiguration: string;
  claudeCodeCommand: string;
}

export type AiAccess = { state: "off" } | { state: "onFromTemporaryFolder" } | { state: "on"; setup: AiSetup };

export const aiAccessApi = {
  aiAccess: () => invoke<AiAccess>("ai_access"),
  setAiAccess: (enabled: boolean) => invoke<AiAccess>("set_ai_access", { enabled }),
};
