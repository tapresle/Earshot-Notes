import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { sentence } from "./sentence";

export interface Meeting {
  id: number;
  title: string;
  createdAt: number;
  startedAt: number | null;
  endedAt: number | null;
}

export interface MeetingCursor {
  createdAt: number;
  id: number;
}

export interface MeetingPage {
  meetings: Meeting[];
  next: MeetingCursor | null;
}

export const MEETING_PAGE_SIZE = 50;

export interface MeetingDetail extends Meeting {
  notesMarkdown: string;
  notesUpdatedAt: number;
  voiceGroupsError: string | null;
}

export interface TranscriptSegment {
  id: number;
  meetingId: number;
  source: "me" | "them";
  startMs: number;
  endMs: number;
  text: string;
  language: string | null;
  speaker: string | null;
}

export type Source = TranscriptSegment["source"];

export interface TranscriptPreview {
  meetingId: number;
  source: Source;
  startMs: number;
  text: string;
}

export type Sensitivity = "low" | "normal" | "high";

export interface SpeechSensitivity {
  me: Sensitivity;
  them: Sensitivity;
}

export type KeepLoaded = "never" | "fiveMinutes" | "fifteenMinutes" | "always";

export type CallStart = "ask" | "record";

export type NotificationPermission = "unavailable" | "notAsked" | "denied" | "allowed";

export interface SourceProblem {
  source: Source;
  message: string;
}

export interface StartReport {
  unavailable: SourceProblem[];
}

export interface RecordingIssue extends SourceProblem {
  meetingId: number;
}

export interface TranscriptRemoved {
  meetingId: number;
  ids: number[];
}

export interface RecordingChanged {
  meetingId: number | null;
}

export interface MeetingOpen {
  meetingId: number;
}

export interface VocabularyTerm {
  term: string;
  heardAs: string[];
}

export interface SavedVocabulary {
  terms: VocabularyTerm[];
  updated: number;
}

export interface SummaryInstructions {
  default: string;
  rules: string;
  custom: string | null;
  maxChars: number;
}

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

export interface Summary {
  id: number;
  meetingId: number;
  uptoMs: number;
  isFinal: boolean;
  bodyMarkdown: string;
  modelId: string;
  createdAt: number;
}

export interface ModelRecord {
  id: string;
  displayName: string;
  filePath: string;
  sizeBytes: number;
  sha256: string;
  source: "import" | "download";
  sourceUrl: string | null;
  version: string | null;
  minRuntime: string | null;
  addedAt: number;
}

export interface HuggingFaceSource {
  repo: string;
  quantization: string;
  revision: string;
  variant?: string | null;
}

export type DownloadPhase = { phase: "downloading"; received: number; total: number } | { phase: "verifying" };

export interface AvailableModel {
  id: string;
  displayName: string;
  description: string;
  fileName: string;
  sizeBytes: number;
  huggingFace: HuggingFaceSource;
  recommended: boolean;
  installed: boolean;
  partialBytes: number;
  download: DownloadPhase | null;
}

export type DownloadProgress = DownloadPhase & { modelId: string };

export interface VoiceGrouping {
  enabled: boolean;
  available: boolean;
}

export interface VoiceModelStatus {
  sizeBytes: number;
  installed: boolean;
  partialBytes: number;
  download: DownloadPhase | null;
}

export interface VoiceGroups {
  meetingId: number;
  error: string | null;
}

export interface DownloadFailed {
  modelId: string;
  message: string;
  cancelled: boolean;
}

export type SummaryStage = { stage: "loading" } | { stage: "reading"; part: number; parts: number } | { stage: "writing" };

export type SummaryProgress = SummaryStage & { meetingId: number };

export interface SummaryText {
  meetingId: number;
  text: string;
}

export interface SummaryDone {
  meetingId: number;
  summary: Summary;
  title: string | null;
}

export interface SummaryFailed {
  meetingId: number;
  message: string;
  cancelled: boolean;
}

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

export interface ExportReport {
  written: string[];
  failed: { title: string; message: string }[];
}

export interface FolderExport extends ExportReport {
  folder: string;
}

export interface TranscriptionOption {
  id: string;
  displayName: string;
  description: string;
  bundled: boolean;
  sizeBytes: number;
  installed: boolean;
  partialBytes: number;
  download: DownloadPhase | null;
  huggingFace: HuggingFaceSource | null;
}

export interface TranscriptionModels {
  models: TranscriptionOption[];
  selectedId: string;
  unavailable: string | null;
}

export interface InputDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

export type InstalledModel = ModelRecord & {
  huggingFace: HuggingFaceSource | null;
};

export interface InstalledModels {
  models: InstalledModel[];
  selectedId: string | null;
}

export type Permission = "notDetermined" | "restricted" | "denied" | "authorized";

export type PrivacyPane = "microphone" | "systemAudio" | "accessibility";

export type CallApp = "zoom" | "slack";

export interface SpeakerNaming {
  enabled: boolean;
  allowed: boolean;
}

export interface CommandError {
  kind: "notFound" | "conflict" | "unavailable" | "invalid" | "internal";
  message: string;
  missing?: "meeting" | "model";
}

export function isCommandError(error: unknown): error is CommandError {
  return typeof error === "object" && error !== null && "kind" in error && "message" in error;
}

export function errorMessage(error: unknown): string {
  if (!isCommandError(error)) return "Something went wrong.";
  switch (error.kind) {
    case "notFound":
      switch (error.missing) {
        case "meeting":
          return "That meeting no longer exists.";
        case "model":
          return "That local AI model is no longer installed.";
        default:
          return sentence(error.message);
      }
    case "conflict":
    case "unavailable":
    case "invalid":
      return sentence(error.message);
    case "internal":
      return "The app couldn't read or write your meetings.";
  }
}

export const api = {
  createMeeting: (title = "") => invoke<Meeting>("create_meeting", { title }),
  listMeetings: (query = "", after: MeetingCursor | null = null, limit = MEETING_PAGE_SIZE) =>
    invoke<MeetingPage>("list_meetings", { query: query.trim() || null, after, limit }),
  getMeeting: (id: number) => invoke<MeetingDetail>("get_meeting", { id }),
  renameMeeting: (id: number, title: string) => invoke<string>("rename_meeting", { id, title }),
  updateNotes: (id: number, bodyMarkdown: string) => invoke<number>("update_notes", { id, bodyMarkdown }),
  deleteMeeting: (id: number) => invoke<void>("delete_meeting", { id }),
  startRecording: (meetingId: number) => invoke<StartReport>("start_recording", { meetingId }),
  stopRecording: () => invoke<number | null>("stop_recording"),
  activeRecording: () => invoke<number | null>("active_recording"),
  listTranscript: (meetingId: number) => invoke<TranscriptSegment[]>("list_transcript", { meetingId }),
  onTranscriptSegment: (handler: (segment: TranscriptSegment) => void): Promise<UnlistenFn> =>
    listen<TranscriptSegment>("transcript:segment", (event) => handler(event.payload)),
  onTranscriptPreview: (handler: (preview: TranscriptPreview) => void): Promise<UnlistenFn> =>
    listen<TranscriptPreview>("transcript:preview", (event) => handler(event.payload)),
  onTranscriptRemoved: (handler: (removed: TranscriptRemoved) => void): Promise<UnlistenFn> =>
    listen<TranscriptRemoved>("transcript:removed", (event) => handler(event.payload)),
  onRecordingIssue: (handler: (issue: RecordingIssue) => void): Promise<UnlistenFn> =>
    listen<RecordingIssue>("recording:issue", (event) => handler(event.payload)),
  onRecordingChanged: (handler: (change: RecordingChanged) => void): Promise<UnlistenFn> =>
    listen<RecordingChanged>("recording:changed", (event) => handler(event.payload)),
  onMeetingOpen: (handler: (open: MeetingOpen) => void): Promise<UnlistenFn> =>
    listen<MeetingOpen>("meeting:open", (event) => handler(event.payload)),
  launchAtLogin: () => invoke<LaunchAtLogin>("launch_at_login"),
  setLaunchAtLogin: (enabled: boolean) => invoke<LaunchAtLogin>("set_launch_at_login", { enabled }),

  summarizeMeeting: (meetingId: number) => invoke<void>("summarize_meeting", { meetingId }),
  cancelSummary: () => invoke<boolean>("cancel_summary"),
  activeSummary: () => invoke<number | null>("active_summary"),
  latestSummary: (meetingId: number) => invoke<Summary | null>("latest_summary", { meetingId }),
  selectedModel: () => invoke<ModelRecord | null>("selected_model"),
  askMeeting: (meetingId: number, question: string) => invoke<void>("ask_meeting", { meetingId, question }),
  cancelChat: () => invoke<boolean>("cancel_chat"),
  activeChat: () => invoke<number | null>("active_chat"),
  chatMessages: (meetingId: number) => invoke<ChatMessage[]>("chat_messages", { meetingId }),
  availableModels: () => invoke<AvailableModel[]>("available_models"),
  downloadModel: (modelId: string) => invoke<void>("download_model", { modelId }),
  cancelDownload: () => invoke<boolean>("cancel_download"),
  onDownloadProgress: (handler: (event: DownloadProgress) => void): Promise<UnlistenFn> =>
    listen<DownloadProgress>("model:download-progress", (event) => handler(event.payload)),
  onDownloadDone: (handler: (event: { model: ModelRecord }) => void): Promise<UnlistenFn> =>
    listen<{ model: ModelRecord }>("model:download-done", (event) => handler(event.payload)),
  onDownloadFailed: (handler: (event: DownloadFailed) => void): Promise<UnlistenFn> =>
    listen<DownloadFailed>("model:download-failed", (event) => handler(event.payload)),
  importModel: () => invoke<ModelRecord | null>("import_model"),
  exportMeeting: (meetingId: number) => invoke<string | null>("export_meeting", { meetingId }),
  exportMeetings: (meetingIds: number[] | null) => invoke<FolderExport | null>("export_meetings", { meetingIds }),
  transcriptionModels: () => invoke<TranscriptionModels>("transcription_models"),
  selectTranscriptionModel: (modelId: string) => invoke<void>("select_transcription_model", { modelId }),
  downloadTranscriptionModel: (modelId: string) => invoke<void>("download_transcription_model", { modelId }),
  removeTranscriptionModel: (modelId: string) => invoke<void>("remove_transcription_model", { modelId }),
  onTranscriptionDownloadProgress: (handler: (event: DownloadProgress) => void): Promise<UnlistenFn> =>
    listen<DownloadProgress>("transcription:download-progress", (event) => handler(event.payload)),
  onTranscriptionDownloadDone: (handler: (event: { modelId: string }) => void): Promise<UnlistenFn> =>
    listen<{ modelId: string }>("transcription:download-done", (event) => handler(event.payload)),
  onTranscriptionDownloadFailed: (handler: (event: DownloadFailed) => void): Promise<UnlistenFn> =>
    listen<DownloadFailed>("transcription:download-failed", (event) => handler(event.payload)),
  renameSpeaker: (meetingId: number, from: string, to: string) =>
    invoke<TranscriptSegment[]>("rename_speaker", { meetingId, from, to }),
  groupSpeakers: () => invoke<VoiceGrouping>("group_speakers"),
  setGroupSpeakers: (enabled: boolean) => invoke<VoiceGrouping>("set_group_speakers", { enabled }),
  voiceModelStatus: () => invoke<VoiceModelStatus>("voice_model_status"),
  downloadVoiceModel: () => invoke<void>("download_voice_model"),
  onVoiceDownloadProgress: (handler: (event: DownloadProgress) => void): Promise<UnlistenFn> =>
    listen<DownloadProgress>("voice:download-progress", (event) => handler(event.payload)),
  onVoiceDownloadDone: (handler: (event: { modelId: string }) => void): Promise<UnlistenFn> =>
    listen<{ modelId: string }>("voice:download-done", (event) => handler(event.payload)),
  onVoiceDownloadFailed: (handler: (event: DownloadFailed) => void): Promise<UnlistenFn> =>
    listen<DownloadFailed>("voice:download-failed", (event) => handler(event.payload)),
  onVoiceGroups: (handler: (event: VoiceGroups) => void): Promise<UnlistenFn> =>
    listen<VoiceGroups>("voice:groups", (event) => handler(event.payload)),
  inputDevices: () => invoke<InputDevice[]>("input_devices"),
  inputDevice: () => invoke<string | null>("input_device"),
  setInputDevice: (deviceId: string | null) => invoke<void>("set_input_device", { deviceId }),
  keepAudio: () => invoke<boolean>("keep_audio"),
  setKeepAudio: (enabled: boolean) => invoke<void>("set_keep_audio", { enabled }),
  recordNewMeetings: () => invoke<boolean>("record_new_meetings"),
  setRecordNewMeetings: (enabled: boolean) => invoke<void>("set_record_new_meetings", { enabled }),
  recordCalls: () => invoke<boolean>("record_calls"),
  setRecordCalls: (enabled: boolean) => invoke<void>("set_record_calls", { enabled }),
  stopWhenCallEnds: () => invoke<boolean>("stop_when_call_ends"),
  setStopWhenCallEnds: (enabled: boolean) => invoke<void>("set_stop_when_call_ends", { enabled }),
  callStart: () => invoke<CallStart>("call_start"),
  setCallStart: (start: CallStart) => invoke<void>("set_call_start", { start }),
  notificationPermission: () => invoke<NotificationPermission>("notification_permission"),
  speakerNaming: (app: CallApp) => invoke<SpeakerNaming>("speaker_naming", { app }),
  setSpeakerNaming: (app: CallApp, enabled: boolean) => invoke<SpeakerNaming>("set_speaker_naming", { app, enabled }),
  callWindowDetails: (app: CallApp) => invoke<string>("call_window_details", { app }),
  summarizeOnStop: () => invoke<boolean>("summarize_on_stop"),
  setSummarizeOnStop: (enabled: boolean) => invoke<void>("set_summarize_on_stop", { enabled }),
  colorSpeakers: () => invoke<boolean>("color_speakers"),
  setColorSpeakers: (enabled: boolean) => invoke<void>("set_color_speakers", { enabled }),
  recordingsSize: () => invoke<number>("recordings_size"),
  deleteAllRecordings: () => invoke<number>("delete_all_recordings"),
  showRecordings: () => invoke<void>("show_recordings"),
  speechSensitivity: () => invoke<SpeechSensitivity>("speech_sensitivity"),
  setSpeechSensitivity: (source: Source, level: Sensitivity) =>
    invoke<void>("set_speech_sensitivity", { source, level }),
  installedModels: () => invoke<InstalledModels>("installed_models"),
  selectModel: (modelId: string) => invoke<void>("select_model", { modelId }),
  keepModelLoaded: () => invoke<KeepLoaded>("keep_model_loaded"),
  setKeepModelLoaded: (keep: KeepLoaded) => invoke<void>("set_keep_model_loaded", { keep }),
  openModelPage: (modelId: string) => invoke<void>("open_model_page", { modelId }),
  vocabulary: () => invoke<VocabularyTerm[]>("vocabulary"),
  setVocabulary: (terms: VocabularyTerm[]) => invoke<SavedVocabulary>("set_vocabulary", { terms }),
  summaryInstructions: () => invoke<SummaryInstructions>("summary_instructions"),
  setSummaryInstructions: (text: string | null) =>
    invoke<SummaryInstructions>("set_summary_instructions", { text }),
  checkForUpdate: () => invoke<UpdateCheck>("check_for_update"),
  openReleasePage: (version: string) => invoke<void>("open_release_page", { version }),
  removeModel: (modelId: string) => invoke<void>("remove_model", { modelId }),
  micPermission: () => invoke<Permission>("mic_permission"),
  requestMicPermission: () => invoke<Permission>("request_mic_permission"),
  systemAudioPermission: () => invoke<Permission | null>("system_audio_permission"),
  requestSystemAudioPermission: () => invoke<Permission | null>("request_system_audio_permission"),
  openPrivacySettings: (pane: PrivacyPane) => invoke<void>("open_privacy_settings", { pane }),
  setupComplete: () => invoke<boolean>("setup_complete"),
  setSetupComplete: (complete: boolean) => invoke<void>("set_setup_complete", { complete }),
  onSummaryProgress: (handler: (event: SummaryProgress) => void): Promise<UnlistenFn> =>
    listen<SummaryProgress>("summary:progress", (event) => handler(event.payload)),
  onSummaryText: (handler: (event: SummaryText) => void): Promise<UnlistenFn> =>
    listen<SummaryText>("summary:text", (event) => handler(event.payload)),
  onSummaryDone: (handler: (event: SummaryDone) => void): Promise<UnlistenFn> =>
    listen<SummaryDone>("summary:done", (event) => handler(event.payload)),
  onSummaryFailed: (handler: (event: SummaryFailed) => void): Promise<UnlistenFn> =>
    listen<SummaryFailed>("summary:failed", (event) => handler(event.payload)),
  onChatProgress: (handler: (event: ChatProgress) => void): Promise<UnlistenFn> =>
    listen<ChatProgress>("chat:progress", (event) => handler(event.payload)),
  onChatText: (handler: (event: ChatText) => void): Promise<UnlistenFn> =>
    listen<ChatText>("chat:text", (event) => handler(event.payload)),
  onChatDone: (handler: (event: ChatDone) => void): Promise<UnlistenFn> =>
    listen<ChatDone>("chat:done", (event) => handler(event.payload)),
  onChatFailed: (handler: (event: ChatFailed) => void): Promise<UnlistenFn> =>
    listen<ChatFailed>("chat:failed", (event) => handler(event.payload)),
};
