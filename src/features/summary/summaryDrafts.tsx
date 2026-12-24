import { createContext, type ReactNode, useCallback, useContext, useMemo, useState } from "react";

export interface SummaryDraft {
  summaryId: number;
  text: string;
  saving: boolean;
  error: string | null;
}

interface SummaryDrafts {
  drafts: ReadonlyMap<number, SummaryDraft>;
  setDraft: (meetingId: number, draft: SummaryDraft | null) => void;
}

const SummaryDraftsContext = createContext<SummaryDrafts | null>(null);

export function SummaryDraftsProvider({ children }: { children: ReactNode }) {
  const [drafts, setDrafts] = useState<ReadonlyMap<number, SummaryDraft>>(new Map());
  const setDraft = useCallback((meetingId: number, draft: SummaryDraft | null) => {
    setDrafts((current) => {
      const next = new Map(current);
      if (draft) next.set(meetingId, draft);
      else next.delete(meetingId);
      return next;
    });
  }, []);
  const value = useMemo(() => ({ drafts, setDraft }), [drafts, setDraft]);

  return <SummaryDraftsContext.Provider value={value}>{children}</SummaryDraftsContext.Provider>;
}

export function useSummaryDraft(meetingId: number): [SummaryDraft | null, (draft: SummaryDraft | null) => void] {
  const shared = useContext(SummaryDraftsContext);
  if (!shared) throw new Error("useSummaryDraft needs a SummaryDraftsProvider above it");
  const { drafts, setDraft } = shared;
  const set = useCallback((draft: SummaryDraft | null) => setDraft(meetingId, draft), [meetingId, setDraft]);
  return [drafts.get(meetingId) ?? null, set];
}
