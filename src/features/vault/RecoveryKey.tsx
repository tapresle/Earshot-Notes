import { useEffect, useState } from "react";

const CONFIRMATION_MS = 2_000;

export function RecoveryKey({ value }: { value: string }) {
  const [result, setResult] = useState<"none" | "copied" | "failed">("none");

  useEffect(() => {
    if (result !== "copied") return;
    const timer = setTimeout(() => setResult("none"), CONFIRMATION_MS);
    return () => clearTimeout(timer);
  }, [result]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setResult("copied");
    } catch {
      setResult("failed");
    }
  }

  return (
    <>
      <div className="recovery-key">
        <code>{value}</code>
        <span className="recovery-key-copy">
          <span role="status">{result === "copied" && "Copied"}</span>
          <button type="button" className="button subtle" onClick={() => void copy()}>
            Copy
          </button>
        </span>
      </div>
      {result === "failed" && (
        <p className="field-error" role="alert">
          Earshot Notes couldn't copy the recovery key. Try again.
        </p>
      )}
    </>
  );
}
