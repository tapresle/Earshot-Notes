import { useState } from "react";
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
  const running = state.run.kind === "running";

  async function summarize() {
    setError(null);
    onStarted();
    if (!state.model) return;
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
    </div>
  );
}
