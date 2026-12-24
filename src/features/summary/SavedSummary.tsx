import type { Ref } from "react";
import type { Summary } from "../../lib/api";
import { CopySummaryButton } from "./CopySummaryButton";
import { Markdown } from "./Markdown";
import { partialSummaryLine } from "./partialSummary";

interface SavedSummaryProps {
  summary: Summary;
  onEdit: () => void;
  editButton: Ref<HTMLButtonElement>;
}

export function SavedSummary({ summary, onEdit, editButton }: SavedSummaryProps) {
  return (
    <>
      <div className="summary-header">
        <p className="summary-meta">
          {summary.isFinal ? "Summary of the whole meeting" : partialSummaryLine(summary.uptoMs)}
        </p>
        {summary.edited && <span className="summary-edited">Edited</span>}
        <div className="summary-actions">
          <CopySummaryButton summary={summary} />
          <button type="button" className="button subtle" ref={editButton} onClick={onEdit}>
            Edit
          </button>
        </div>
      </div>
      <Markdown source={summary.bodyMarkdown} />
    </>
  );
}
