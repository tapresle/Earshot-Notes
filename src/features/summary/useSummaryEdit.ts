import { useState } from "react";
import { api, errorMessage, type Summary } from "../../lib/api";

export interface SummaryDraft {
  summaryId: number;
  text: string;
  saving: boolean;
  error: string | null;
}

export interface SummaryEdit {
  draft: SummaryDraft | null;
  begin: (summary: Summary) => void;
  change: (text: string) => void;
  cancel: () => void;
  save: () => Promise<void>;
}

export function useSummaryEdit(meetingId: number, onSaved: (summary: Summary) => void): SummaryEdit {
  const [draft, setDraft] = useState<SummaryDraft | null>(null);

  async function save() {
    if (!draft || draft.saving) return;
    setDraft({ ...draft, saving: true, error: null });
    try {
      onSaved(await api.editSummary(meetingId, draft.summaryId, draft.text));
      setDraft(null);
    } catch (error) {
      setDraft({ ...draft, saving: false, error: errorMessage(error) });
    }
  }

  return {
    draft,
    begin: ({ id, bodyMarkdown }) => setDraft({ summaryId: id, text: bodyMarkdown, saving: false, error: null }),
    change: (text) => draft && setDraft({ ...draft, text }),
    cancel: () => setDraft(null),
    save,
  };
}
