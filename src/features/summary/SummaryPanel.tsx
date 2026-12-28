import { useEffect, useRef } from "react";
import type { SummaryStage } from "../../lib/api";
import { Markdown } from "./Markdown";
import { ModelSetup } from "../models/ModelSetup";
import { SavedSummary } from "./SavedSummary";
import { SummaryEditor } from "./SummaryEditor";
import type { SummaryState } from "./useSummary";

const stageText = (stage: SummaryStage): string => {
  switch (stage.stage) {
    case "loading":
      return "Loading the model…";
    case "reading":
      return `Reading the transcript, part ${stage.part} of ${stage.parts}…`;
    case "writing":
      return "Writing notes…";
  }
};

interface SummaryPanelProps {
  state: SummaryState;
  recording: boolean;
  shown: boolean;
}

export function SummaryPanel({ state, recording, shown }: SummaryPanelProps) {
  const { loading, loadError, summary, model, run, edit } = state;
  const { draft } = edit;
  const editButton = useRef<HTMLButtonElement>(null);
  const editing = draft !== null;
  const wasEditing = useRef(editing);

  useEffect(() => {
    if (wasEditing.current && !editing && document.activeElement === document.body) editButton.current?.focus();
    wasEditing.current = editing;
  }, [editing]);

  if (run.kind === "running") {
    return (
      <section className="summary" aria-busy="true">
        <div className="summary-status">
          <span role="status">{stageText(run.stage)}</span>
          <button type="button" className="button subtle" onClick={state.cancel}>
            Cancel
          </button>
        </div>
        {run.text && <Markdown source={run.text} />}
      </section>
    );
  }

  if (draft) {
    return (
      <section className="summary is-editing">
        <SummaryEditor draft={draft} edit={edit} />
      </section>
    );
  }

  if (loading) return <p className="empty-hint">Loading summary…</p>;
  if (loadError) {
    return (
      <div className="inline-error" role="alert">
        <p>{loadError}</p>
        <button type="button" className="button" onClick={state.reload}>
          Try again
        </button>
      </div>
    );
  }

  return (
    <section className="summary">
      {run.kind === "failed" && (
        <p className={run.cancelled ? "field-warning" : "field-error"} role="alert">
          {run.cancelled ? "Summary cancelled." : `Couldn't write the summary: ${run.message}.`}
        </p>
      )}
      {!model ? (
        <ModelSetup shown={shown} onReady={state.setModel} />
      ) : summary ? (
        <SavedSummary
          summary={summary}
          recording={recording}
          onEdit={() => edit.begin(summary)}
          onRestore={state.restore}
          editButton={editButton}
        />
      ) : (
        <p className="empty-hint">
          No summary yet. Click <strong>Summarize</strong> to turn your notes and the transcript into meeting notes.
        </p>
      )}
    </section>
  );
}
