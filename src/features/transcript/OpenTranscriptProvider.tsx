import { createContext, type ReactNode, useContext } from "react";
import { useMarks } from "../marks/useMarks";
import { useTranscript } from "./useTranscript";

type OpenTranscript = ReturnType<typeof useTranscript> & ReturnType<typeof useMarks>;

const OpenTranscriptContext = createContext<OpenTranscript | null>(null);

export function OpenTranscriptProvider({ meetingId, children }: { meetingId: number | null; children: ReactNode }) {
  const transcript = useTranscript(meetingId);
  const marks = useMarks(meetingId);

  return (
    <OpenTranscriptContext.Provider value={{ ...transcript, ...marks }}>{children}</OpenTranscriptContext.Provider>
  );
}

export function useOpenTranscript(): OpenTranscript {
  const shared = useContext(OpenTranscriptContext);
  if (!shared) throw new Error("useOpenTranscript needs an OpenTranscriptProvider above it");
  return shared;
}
