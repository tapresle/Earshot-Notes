import { useState } from "react";
import type { SummaryStage } from "../../lib/api";
import { CopySummaryButton } from "./CopySummaryButton";
import { Markdown } from "./Markdown";
import { ModelSetup } from "../models/ModelSetup";
import { partialSummaryLine } from "./partialSummary";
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

export function SummaryPanel({ state }: { state: SummaryState }) {
  const { loading, loadError, summary, model, run } = state;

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

  return (
    <section className="summary">
      {run.kind === "failed" && (
        <p className={run.cancelled ? "field-warning" : "field-error"} role="alert">
          {run.cancelled ? "Summary cancelled." : `Couldn't write the summary: ${run.message}.`}
        </p>
      )}
      {!model ? (
        <ModelSetup onReady={state.setModel} />
      ) : summary ? (
        <>
          <div className="summary-header">
            <p className="summary-meta">
              {summary.isFinal ? "Summary of the whole meeting" : partialSummaryLine(summary.uptoMs)}
            </p>
            <CopySummaryButton summary={summary} />
          </div>
          <Markdown source={summary.bodyMarkdown} />
        </>
      ) : (
        <p className="empty-hint">
          No summary yet. Click <strong>Summarize</strong> to turn your notes and the transcript into meeting notes.
        </p>
      )}
    </section>
  );
}

export function SummarizeButton({
  state,
  recording,
  onStarted,
}: {
  state: SummaryState;
  recording: boolean;
  onStarted: () => void;
}) {
  const [error, setError] = useState<string | null>(null);
  const running = state.run.kind === "running";

  async function summarize() {
    setError(null);
    onStarted();
    if (!state.model) return;
    setError(await state.start());
  }

  return (
    <div className="summarize-control">
      <button type="button" className="button" onClick={() => void summarize()} disabled={running || state.loading}>
        {running ? "Summarizing…" : recording ? "Summarize so far" : "Summarize"}
      </button>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
