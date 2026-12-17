import { invoke } from "@tauri-apps/api/core";

export type CallStart = "ask" | "record";

export type NotificationPermission = "unavailable" | "notAsked" | "denied" | "allowed";

export const callsApi = {
  recordCalls: () => invoke<boolean>("record_calls"),
  setRecordCalls: (enabled: boolean) => invoke<void>("set_record_calls", { enabled }),
  stopWhenCallEnds: () => invoke<boolean>("stop_when_call_ends"),
  setStopWhenCallEnds: (enabled: boolean) => invoke<void>("set_stop_when_call_ends", { enabled }),
  callStart: () => invoke<CallStart>("call_start"),
  setCallStart: (start: CallStart) => invoke<void>("set_call_start", { start }),
  notificationPermission: () => invoke<NotificationPermission>("notification_permission"),
};
