import { useEffect, useState } from "react";
import type { Summary } from "../../lib/api";
import { copySummary } from "./summaryCopy";

const CONFIRMATION_MS = 2_000;

export function CopySummaryButton({ summary }: { summary: Summary }) {
  const [result, setResult] = useState<"none" | "copying" | "copied" | "failed">("none");

  useEffect(() => {
    if (result !== "copied") return;
    const timer = setTimeout(() => setResult("none"), CONFIRMATION_MS);
    return () => clearTimeout(timer);
  }, [result]);

  async function copy() {
    if (result === "copying") return;
    setResult("copying");
    try {
      await copySummary(summary);
      setResult("copied");
    } catch {
      setResult("failed");
    }
  }

  return (
    <div className="copy-summary">
      <span role="status">{result === "copied" && "Copied"}</span>
      {result === "failed" && (
        <span className="field-error" role="alert">
          Earshot Notes couldn't copy the summary. Try again.
        </span>
      )}
      <button type="button" className="button subtle" onClick={() => void copy()}>
        Copy
      </button>
    </div>
  );
}
