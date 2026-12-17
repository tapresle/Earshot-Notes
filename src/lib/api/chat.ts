import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Citation =
  | { kind: "transcript"; label: string; segmentId: number; startMs: number }
  | { kind: "notes"; label: string; text: string };

export interface ChatMessage {
  id: number;
  meetingId: number;
  role: "user" | "assistant";
  bodyMarkdown: string;
  sources: Citation[];
  modelId: string | null;
  createdAt: number;
}

export type ChatStage = { stage: "loading" } | { stage: "writing" };

export type ChatProgress = ChatStage & { meetingId: number };

export interface ChatText {
  meetingId: number;
  text: string;
}

export interface ChatDone {
  meetingId: number;
  question: ChatMessage;
  answer: ChatMessage;
}

export interface ChatFailed {
  meetingId: number;
  message: string;
  cancelled: boolean;
}

export const chatApi = {
  askMeeting: (meetingId: number, question: string) => invoke<void>("ask_meeting", { meetingId, question }),
  cancelChat: () => invoke<boolean>("cancel_chat"),
  activeChat: () => invoke<number | null>("active_chat"),
  chatMessages: (meetingId: number) => invoke<ChatMessage[]>("chat_messages", { meetingId }),
  onChatProgress: (handler: (event: ChatProgress) => void): Promise<UnlistenFn> =>
    listen<ChatProgress>("chat:progress", (event) => handler(event.payload)),
  onChatText: (handler: (event: ChatText) => void): Promise<UnlistenFn> =>
    listen<ChatText>("chat:text", (event) => handler(event.payload)),
  onChatDone: (handler: (event: ChatDone) => void): Promise<UnlistenFn> =>
    listen<ChatDone>("chat:done", (event) => handler(event.payload)),
  onChatFailed: (handler: (event: ChatFailed) => void): Promise<UnlistenFn> =>
    listen<ChatFailed>("chat:failed", (event) => handler(event.payload)),
};
