import { useEffect, useRef } from "react";
import type { VocabularyOffer } from "../../lib/api";
import { sentence } from "../../lib/sentence";

interface VocabularyOfferStepProps {
  titleId: string;
  offer: VocabularyOffer;
  saving: boolean;
  error: string | null;
  onAccept: () => void;
  onClose: () => void;
}

export function VocabularyOfferStep({ titleId, offer, saving, error, onAccept, onClose }: VocabularyOfferStepProps) {
  const dismiss = useRef<HTMLButtonElement>(null);
  const learns = offer.kind === "learn";

  useEffect(() => dismiss.current?.focus(), []);

  return (
    <>
      <h2 id={titleId}>{learns ? "Correct this everywhere?" : "Your edit is saved"}</h2>
      <p>
        {learns
          ? `Add “${offer.term}” to Vocabulary, heard as “${offer.heardAs}”.`
          : `Vocabulary can’t learn “${offer.term}”, heard as “${offer.heardAs}”. ${sentence(offer.reason)}`}
      </p>
      {learns && <p>{effectText(offer.lines, offer.meetings)}</p>}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="dialog-actions">
        <button ref={dismiss} type="button" className="button" onClick={onClose} disabled={saving}>
          {learns ? "Not now" : "Close"}
        </button>
        {learns && (
          <button type="button" className="button primary" onClick={onAccept} disabled={saving}>
            {saving ? "Adding…" : "Add to Vocabulary"}
          </button>
        )}
      </div>
    </>
  );
}

function effectText(lines: number, meetings: number): string {
  if (lines === 0) return "No other saved line has these words. New recordings get the correction.";
  const changed = `${lines} ${lines === 1 ? "line" : "lines"} in ${meetings} ${meetings === 1 ? "meeting" : "meetings"}`;
  return `This changes ${changed}, and new recordings get the correction.`;
}
