import { useEffect, useState } from "react";

const CONFIRMATION_MS = 2_000;

export function CopyButton({
  label,
  name = label,
  value,
  onFailureChange,
}: {
  label: string;
  name?: string;
  value: string;
  onFailureChange: (failed: boolean) => void;
}) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), CONFIRMATION_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      onFailureChange(false);
    } catch {
      setCopied(false);
      onFailureChange(true);
    }
  }

  return (
    <>
      <button type="button" className="button" aria-label={name} onClick={() => void copy()}>
        {label}
      </button>
      <span role="status">{copied && "Copied"}</span>
    </>
  );
}
