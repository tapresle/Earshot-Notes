import { sentence } from "../sentence";

export interface CommandError {
  kind: "notFound" | "conflict" | "unavailable" | "invalid" | "internal";
  message: string;
  missing?: "meeting" | "transcriptLine" | "model";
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
        case "transcriptLine":
          return "That line is no longer in the transcript. Copy your text if you need it.";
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
