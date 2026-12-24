import { useState } from "react";
import { ReplaceSummaryDialog } from "./ReplaceSummaryDialog";
import type { SummaryState } from "./useSummary";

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
  const [asking, setAsking] = useState(false);
  const running = state.run.kind === "running";

  async function summarize() {
    setError(null);
    onStarted();
    if (!state.model) return;
    if (state.summary?.edited) setAsking(true);
    else await start();
  }

  async function start() {
    setError(await state.start());
  }

  return (
    <div className="summarize-control">
      <button type="button" className="button" onClick={() => void summarize()} disabled={running || state.loading || state.edit.draft !== null}>
        {running ? "Summarizing…" : recording ? "Summarize so far" : "Summarize"}
      </button>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      {asking && <ReplaceSummaryDialog onReplace={() => void start()} onClose={() => setAsking(false)} />}
    </div>
  );
}
