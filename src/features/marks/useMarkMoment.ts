import { useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";

export const OUTCOME_MS = 2_000;

export type MarkOutcome = { kind: "marked" } | { kind: "failed"; message: string };

export function useMarkMoment({ hideFailure }: { hideFailure: boolean }) {
  const [outcome, setOutcome] = useState<MarkOutcome | null>(null);
  const [marking, setMarking] = useState(false);

  useEffect(() => {
    const hides = outcome?.kind === "marked" || (outcome?.kind === "failed" && hideFailure);
    if (!hides) return;
    const timer = setTimeout(() => setOutcome(null), OUTCOME_MS);
    return () => clearTimeout(timer);
  }, [outcome, hideFailure]);

  function mark() {
    setMarking(true);
    setOutcome(null);
    api
      .markMoment()
      .then(() => setOutcome({ kind: "marked" }))
      .catch((error: unknown) => {
        console.error("couldn't mark the moment", error);
        setOutcome({ kind: "failed", message: errorMessage(error) });
      })
      .finally(() => setMarking(false));
  }

  return { outcome, marking, mark };
}
