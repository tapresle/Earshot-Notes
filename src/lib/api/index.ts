import { aiAccessApi } from "./aiAccess";
import { appApi } from "./app";
import { audioInputApi } from "./audioInput";
import { callsApi } from "./calls";
import { chatApi } from "./chat";
import { correctionsApi } from "./corrections";
import { exportApi } from "./export";
import { marksApi } from "./marks";
import { meetingsApi } from "./meetings";
import { modelsApi } from "./models";
import { overlayApi } from "./overlay";
import { recordingApi } from "./recording";
import { recordingsApi } from "./recordings";
import { setupApi } from "./setup";
import { speakersApi } from "./speakers";
import { summariesApi } from "./summaries";
import { transcriptionApi } from "./transcription";
import { vaultApi } from "./vault";
import { vocabularyApi } from "./vocabulary";

export * from "./aiAccess";
export * from "./app";
export * from "./audioInput";
export * from "./calls";
export * from "./chat";
export * from "./corrections";
export * from "./errors";
export * from "./export";
export * from "./marks";
export * from "./meetings";
export * from "./models";
export * from "./overlay";
export * from "./recording";
export * from "./recordings";
export * from "./setup";
export * from "./speakers";
export * from "./summaries";
export * from "./transcription";
export * from "./vault";
export * from "./vocabulary";

export const api = {
  ...meetingsApi,
  ...recordingApi,
  ...correctionsApi,
  ...marksApi,
  ...overlayApi,
  ...recordingsApi,
  ...audioInputApi,
  ...callsApi,
  ...summariesApi,
  ...chatApi,
  ...modelsApi,
  ...transcriptionApi,
  ...vocabularyApi,
  ...speakersApi,
  ...exportApi,
  ...setupApi,
  ...appApi,
  ...vaultApi,
  ...aiAccessApi,
};
