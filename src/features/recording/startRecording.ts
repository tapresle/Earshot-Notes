import { api, errorMessage, type SourceProblem } from "../../lib/api";

export type StartOutcome = { ok: true; problems: SourceProblem[] } | { ok: false; error: string };

export function startRecording(meetingId: number): Promise<StartOutcome> {
  return api.startRecording(meetingId).then(
    (report) => ({ ok: true, problems: report.unavailable }),
    (error: unknown) => ({ ok: false, error: errorMessage(error) }),
  );
}
