import { type Ref, useState } from "react";
import type { Summary } from "../../lib/api";
import { CopySummaryButton } from "./CopySummaryButton";
import { Markdown } from "./Markdown";
import { partialSummaryLine } from "./partialSummary";

interface SavedSummaryProps {
  summary: Summary;
  recording: boolean;
  onEdit: () => void;
  onRestore: () => Promise<string | null>;
  editButton: Ref<HTMLButtonElement>;
}

export function SavedSummary({ summary, recording, onEdit, onRestore, editButton }: SavedSummaryProps) {
  const [restoring, setRestoring] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function restore() {
    setRestoring(true);
    setError(await onRestore());
    setRestoring(false);
  }

  return (
    <>
      <div className="summary-header">
        <p className="summary-meta">
          {summary.isFinal ? "Summary of the whole meeting" : partialSummaryLine(summary.uptoMs)}
        </p>
        {!summary.isFinal && !recording && (
          <p className="summary-meta">
            To cover the rest, click <strong>Summarize</strong>.
          </p>
        )}
        {summary.edited && <span className="summary-edited">Edited</span>}
        <div className="summary-actions">
          <CopySummaryButton summary={summary} />
          <button type="button" className="button subtle" ref={editButton} onClick={onEdit} disabled={restoring}>
            Edit
          </button>
          {summary.canRestore && (
            <button type="button" className="button subtle" onClick={() => void restore()} disabled={restoring}>
              Restore previous version
            </button>
          )}
        </div>
      </div>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <Markdown source={summary.bodyMarkdown} />
    </>
  );
}
