import { useMarkMoment } from "./useMarkMoment";

export function MarkMoment() {
  const { outcome, marking, mark } = useMarkMoment({ hideFailure: false });
  return (
    <>
      <button type="button" className="button" disabled={marking} onClick={mark}>
        Mark important moment
      </button>
      {outcome?.kind === "marked" && (
        <span className="recording-indicator" role="status">
          Moment marked.
        </span>
      )}
      {outcome?.kind === "failed" && (
        <p className="field-error" role="alert">
          {outcome.message}
        </p>
      )}
    </>
  );
}
