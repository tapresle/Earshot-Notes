import type { ImportStep } from "../../lib/api";
import { gigabytes } from "./gigabytes";

const STEP_LABELS = { checking: "Checking the file", copying: "Copying the model" };

export function ImportProgress({ step, onCancel }: { step: ImportStep; onCancel: () => void }) {
  return (
    <div className="download-progress">
      {step.step === "waiting" ? (
        <span role="status">Waiting for another import to finish…</span>
      ) : (
        <MeasuredStep label={STEP_LABELS[step.step]} done={step.done} total={step.total} />
      )}
      <button type="button" className="button subtle" onClick={onCancel}>
        Cancel import
      </button>
    </div>
  );
}

function MeasuredStep({ label, done, total }: { label: string; done: number; total: number }) {
  const percent = Math.floor((done / total) * 100);
  return (
    <>
      <progress value={percent} max={100} aria-label={label} />
      <span role="status">
        {`${label}: ${gigabytes(done)} of ${gigabytes(total)} (${percent}%)`}
      </span>
    </>
  );
}
