import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface Meeting {
  id: number;
  title: string;
  /** Unix milliseconds. */
  createdAt: number;
  startedAt: number | null;
  endedAt: number | null;
}

/** The position of the last meeting on a page. The next page starts after it. */
export interface MeetingCursor {
  createdAt: number;
  id: number;
}

export interface MeetingPage {
  meetings: Meeting[];
  /** Where the next page starts, or null on the last page. */
  next: MeetingCursor | null;
}

/** How many meetings the sidebar loads at a time. */
export const MEETING_PAGE_SIZE = 50;

export interface MeetingDetail extends Meeting {
  notesMarkdown: string;
  notesUpdatedAt: number;
}

export interface TranscriptSegment {
  id: number;
  meetingId: number;
  source: "me" | "them";
  /** Milliseconds from the start of the meeting. */
  startMs: number;
  endMs: number;
  text: string;
  language: string | null;
}

export type Source = TranscriptSegment["source"];

/** Tentative text for a source's open segment while recording. Never saved. Empty text clears it. */
export interface TranscriptPreview {
  meetingId: number;
  source: Source;
  /** Milliseconds from the start of the meeting. */
  startMs: number;
  text: string;
}

/** How readily quiet audio counts as speech. Changes apply to the next recording. */
export type Sensitivity = "low" | "normal" | "high";

export interface SpeechSensitivity {
  me: Sensitivity;
  them: Sensitivity;
}

/** How long the local AI model stays loaded after a request. */
export type KeepLoaded = "never" | "fiveMinutes" | "fifteenMinutes" | "always";

/** What a call does when it starts. */
export type CallStart = "ask" | "record";

/** Whether Earshot Notes may show notifications; "unavailable" when macOS can't say. */
export type NotificationPermission = "unavailable" | "notAsked" | "denied" | "allowed";

export interface SourceProblem {
  source: Source;
  message: string;
}

export interface StartReport {
  /** Streams that couldn't start. Recording continues with the others. */
  unavailable: SourceProblem[];
}

export interface RecordingIssue extends SourceProblem {
  meetingId: number;
}

/** A recording started or stopped, from the window or the menu bar. Null means none is running. */
export interface TranscriptRemoved {
  meetingId: number;
  ids: number[];
}

export interface RecordingChanged {
  meetingId: number | null;
}

/** A meeting to open in the meetings view, such as the one a menu bar stop just ended. */
export interface MeetingOpen {
  meetingId: number;
}

/** A name to spell correctly, and what transcription tends to hear instead. */
export interface VocabularyTerm {
  term: string;
  heardAs: string[];
}

/** The vocabulary as saved, and how many transcript lines saving it corrected. */
export interface SavedVocabulary {
  terms: VocabularyTerm[];
  updated: number;
}

/** The instructions summaries follow, and the rules always added after them. */
export interface SummaryInstructions {
  /** The built-in instructions of this version of the app. */
  default: string;
  /** How to read the meeting, added after the instructions in use. */
  rules: string;
  /** Your own instructions, which replace the default; null when you use the default. */
  custom: string | null;
  /** The most characters custom instructions can have. */
  maxChars: number;
}

/** What checking GitHub for a newer release found. */
export interface UpdateCheck {
  current: string;
  latest: string;
  /** Whether `latest` is newer than the running version. */
  newer: boolean;
  /** The latest release's notes, as Markdown without links. */
  notes: string;
}

/** Whether the app opens at login, as macOS reports it. */
export interface LaunchAtLogin {
  enabled: boolean;
  /** Turned on, but waiting for approval in System Settings > General > Login Items. */
  needsApproval: boolean;
  /** False on a platform without login items. */
  available: boolean;
}

export interface Summary {
  id: number;
  meetingId: number;
  /** Transcript covered, in milliseconds from the start of the meeting. */
  uptoMs: number;
  /** False when the meeting was still recording. */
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

/** Exactly which file a model is on Hugging Face. */
export interface HuggingFaceSource {
  repo: string;
  /** The quantization of the weights, such as `Q4_K_M`. */
  quantization: string;
  revision: string;
  /** Which model, such as `large-v3-turbo-q5_0`, for a repository that holds several models, where the quantization alone doesn't say. */
  variant?: string | null;
}

export type DownloadPhase = { phase: "downloading"; received: number; total: number } | { phase: "verifying" };

export interface AvailableModel {
  id: string;
  displayName: string;
  /** One line that helps someone choose between models. */
  description: string;
  fileName: string;
  sizeBytes: number;
  huggingFace: HuggingFaceSource;
  recommended: boolean;
  installed: boolean;
  /** Bytes saved by an earlier, unfinished download. */
  partialBytes: number;
  /** Progress, while this model is downloading. */
  download: DownloadPhase | null;
}

export type DownloadProgress = DownloadPhase & { modelId: string };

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
  /** The title the summary gave a meeting that was still untitled, if any. */
  title: string | null;
}

export interface SummaryFailed {
  meetingId: number;
  message: string;
  cancelled: boolean;
}

/** A source an answer cites, under the label the answer uses, such as `S3`. */
export type Citation =
  | { kind: "transcript"; label: string; segmentId: number; startMs: number }
  | { kind: "notes"; label: string; text: string };

export interface ChatMessage {
  id: number;
  meetingId: number;
  role: "user" | "assistant";
  /** Answers keep their citation labels, such as `[S3]`; `sources` says what each is. */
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

/** A transcription model, and where it stands on this Mac. */
export interface TranscriptionOption {
  id: string;
  displayName: string;
  description: string;
  /** Whether it ships with the app, rather than downloading. */
  bundled: boolean;
  /** The download's size; 0 for a bundled model. */
  sizeBytes: number;
  installed: boolean;
  /** Bytes saved by an earlier, unfinished download. */
  partialBytes: number;
  /** Progress, while this model is downloading. */
  download: DownloadPhase | null;
  huggingFace: HuggingFaceSource | null;
}

export interface TranscriptionModels {
  models: TranscriptionOption[];
  selectedId: string;
  /** Why transcription can't run at all, when it can't. */
  unavailable: string | null;
}

export interface InputDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

export type InstalledModel = ModelRecord & {
  /** Where the model comes from, when it's one the app knows. */
  huggingFace: HuggingFaceSource | null;
};

export interface InstalledModels {
  models: InstalledModel[];
  selectedId: string | null;
}

export type Permission = "notDetermined" | "restricted" | "denied" | "authorized";

export type PrivacyPane = "microphone" | "systemAudio";

export interface CommandError {
  kind: "notFound" | "conflict" | "unavailable" | "invalid" | "internal";
  message: string;
  /** What a `notFound` error couldn't find. */
  missing?: "meeting" | "model";
}

export function isCommandError(error: unknown): error is CommandError {
  return typeof error === "object" && error !== null && "kind" in error && "message" in error;
}

/** A user-facing message for any error thrown by a command. */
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
      // These messages are written for people and explain what to do.
      return sentence(error.message);
    case "internal":
      return "The app couldn't read or write your meetings.";
  }
}

function sentence(message: string): string {
  return `${message.charAt(0).toUpperCase()}${message.slice(1)}.`;
}

export const api = {
  createMeeting: (title = "") => invoke<Meeting>("create_meeting", { title }),
  /**
   * One page of meetings, newest first. With a search query, only meetings whose title, notes, or
   * transcript contain every word. Pass the previous page's `next` to get the following page.
   */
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
  /** What each source is saying now, replaced by its segment once a pause ends it. */
  onTranscriptPreview: (handler: (preview: TranscriptPreview) => void): Promise<UnlistenFn> =>
    listen<TranscriptPreview>("transcript:preview", (event) => handler(event.payload)),
  /** Segments removed after they were shown, such as echo found once its source arrived. */
  onTranscriptRemoved: (handler: (removed: TranscriptRemoved) => void): Promise<UnlistenFn> =>
    listen<TranscriptRemoved>("transcript:removed", (event) => handler(event.payload)),
  onRecordingIssue: (handler: (issue: RecordingIssue) => void): Promise<UnlistenFn> =>
    listen<RecordingIssue>("recording:issue", (event) => handler(event.payload)),
  onRecordingChanged: (handler: (change: RecordingChanged) => void): Promise<UnlistenFn> =>
    listen<RecordingChanged>("recording:changed", (event) => handler(event.payload)),
  /** The meeting the menu bar wants open, such as the one a menu bar stop just ended. */
  onMeetingOpen: (handler: (open: MeetingOpen) => void): Promise<UnlistenFn> =>
    listen<MeetingOpen>("meeting:open", (event) => handler(event.payload)),
  launchAtLogin: () => invoke<LaunchAtLogin>("launch_at_login"),
  setLaunchAtLogin: (enabled: boolean) => invoke<LaunchAtLogin>("set_launch_at_login", { enabled }),

  summarizeMeeting: (meetingId: number) => invoke<void>("summarize_meeting", { meetingId }),
  cancelSummary: () => invoke<boolean>("cancel_summary"),
  activeSummary: () => invoke<number | null>("active_summary"),
  latestSummary: (meetingId: number) => invoke<Summary | null>("latest_summary", { meetingId }),
  selectedModel: () => invoke<ModelRecord | null>("selected_model"),
  /** Asks a question about the meeting; the answer arrives as chat events. */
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
  importModel: (path: string) => invoke<ModelRecord>("import_model", { path }),
  /** Asks the user for a .gguf file. Resolves to null if they cancel. */
  pickModelFile: async (): Promise<string | null> => {
    const path = await open({ multiple: false, directory: false, filters: [{ name: "GGUF model", extensions: ["gguf"] }] });
    return typeof path === "string" ? path : null;
  },
  exportFileName: (meetingId: number) => invoke<string>("export_file_name", { meetingId }),
  exportMeeting: (meetingId: number, path: string) => invoke<string>("export_meeting", { meetingId, path }),
  /** Exports the given meetings, or all of them when `meetingIds` is null. */
  exportMeetings: (meetingIds: number[] | null, folder: string) =>
    invoke<ExportReport>("export_meetings", { meetingIds, folder }),
  /** Asks where to save one file. Resolves to null if the user cancels. */
  pickSavePath: async (defaultName: string): Promise<string | null> =>
    (await save({ defaultPath: defaultName, filters: [{ name: "Markdown", extensions: ["md"] }] })) ?? null,
  /** Asks for a folder. Resolves to null if the user cancels. */
  pickFolder: async (): Promise<string | null> => {
    const path = await open({ directory: true, multiple: false });
    return typeof path === "string" ? path : null;
  },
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
  inputDevices: () => invoke<InputDevice[]>("input_devices"),
  inputDevice: () => invoke<string | null>("input_device"),
  setInputDevice: (deviceId: string | null) => invoke<void>("set_input_device", { deviceId }),
  keepAudio: () => invoke<boolean>("keep_audio"),
  setKeepAudio: (enabled: boolean) => invoke<void>("set_keep_audio", { enabled }),
  /** Whether **New meeting** also starts recording the meeting. */
  recordNewMeetings: () => invoke<boolean>("record_new_meetings"),
  setRecordNewMeetings: (enabled: boolean) => invoke<void>("set_record_new_meetings", { enabled }),
  recordCalls: () => invoke<boolean>("record_calls"),
  setRecordCalls: (enabled: boolean) => invoke<void>("set_record_calls", { enabled }),
  callStart: () => invoke<CallStart>("call_start"),
  setCallStart: (start: CallStart) => invoke<void>("set_call_start", { start }),
  notificationPermission: () => invoke<NotificationPermission>("notification_permission"),
  /** Whether stopping a recording summarizes the meeting. */
  summarizeOnStop: () => invoke<boolean>("summarize_on_stop"),
  setSummarizeOnStop: (enabled: boolean) => invoke<void>("set_summarize_on_stop", { enabled }),
  /** The total size of the kept recordings, in bytes. */
  recordingsSize: () => invoke<number>("recordings_size"),
  /** Deletes every kept recording and resolves to the size left. Refused while recording. */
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
  /** Saves the vocabulary and corrects every stored transcript with it. */
  setVocabulary: (terms: VocabularyTerm[]) => invoke<SavedVocabulary>("set_vocabulary", { terms }),
  summaryInstructions: () => invoke<SummaryInstructions>("summary_instructions"),
  /** Saves custom summary instructions; null, empty text, or the default goes back to the default. */
  setSummaryInstructions: (text: string | null) =>
    invoke<SummaryInstructions>("set_summary_instructions", { text }),
  /** Contacts GitHub. Call only when the user asks. */
  checkForUpdate: () => invoke<UpdateCheck>("check_for_update"),
  openReleasePage: (version: string) => invoke<void>("open_release_page", { version }),
  removeModel: (modelId: string) => invoke<void>("remove_model", { modelId }),
  micPermission: () => invoke<Permission>("mic_permission"),
  requestMicPermission: () => invoke<Permission>("request_mic_permission"),
  /** Null when macOS doesn't let the app check. */
  systemAudioPermission: () => invoke<Permission | null>("system_audio_permission"),
  /** Shows the macOS prompt. Null when the answer can't be read. */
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
