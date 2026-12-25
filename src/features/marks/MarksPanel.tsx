import { useLayoutEffect, useRef, useState } from "react";
import { api, type Mark, type TranscriptSegment } from "../../lib/api";
import { formatOffset } from "../transcript/formatOffset";
import { useOpenTranscript } from "../transcript/OpenTranscriptProvider";
import { showSegment } from "../transcript/showSegment";
import { speakerName } from "../transcript/speakerColors";
import { speakerLabel } from "../transcript/speakerLabel";
import type { TranscriptLoad } from "../transcript/useTranscript";
import { isMarked } from "./isMarked";
import { RemoveMarkButton } from "./RemoveMarkButton";

const NO_LINES: Record<TranscriptLoad["kind"], string> = {
  loading: "Loading transcript…",
  error: "The lines can't be shown.",
  ready: "No speech near this mark.",
};

const entryElementId = (markId: number) => `mark-${markId}`;

export function MarksPanel({ onClosedWithFocus }: { onClosedWithFocus: () => void }) {
  const panelRef = useRef<HTMLDivElement>(null);
  const { marks, marksError, readMarksAgain, segments, load } = useOpenTranscript();

  useLayoutEffect(() => {
    const panel = panelRef.current;
    return () => {
      if (panel?.contains(document.activeElement)) onClosedWithFocus();
    };
  }, [onClosedWithFocus]);

  return (
    <div ref={panelRef}>
      {marksError !== null && (
        <div className="inline-error" role="alert">
          <p>Marks can't be shown. {marksError}</p>
          <button type="button" className="button" onClick={readMarksAgain}>
            Try again
          </button>
        </div>
      )}
      <ol className="marks">
        {marks.map((mark, index) => (
          <MarkEntry
            key={mark.id}
            mark={mark}
            lines={segments.filter((line) => isMarked([mark], line.startMs, line.endMs))}
            withoutLines={NO_LINES[load.kind]}
            neighborId={(marks[index + 1] ?? marks[index - 1])?.id}
          />
        ))}
      </ol>
    </div>
  );
}

interface MarkEntryProps {
  mark: Mark;
  lines: TranscriptSegment[];
  withoutLines: string;
  neighborId: number | undefined;
}

function MarkEntry({ mark, lines, withoutLines, neighborId }: MarkEntryProps) {
  const entryRef = useRef<HTMLLIElement>(null);
  const [removeError, setRemoveError] = useState<string | null>(null);
  const [first] = lines;
  const clickedAt = formatOffset(mark.toMs);
  const time = <time className="mark-time">{clickedAt}</time>;

  function focusNeighbor() {
    setRemoveError(null);
    const focused = document.activeElement;
    const lostFocus = focused === document.body || entryRef.current?.contains(focused);
    if (lostFocus && neighborId !== undefined) document.getElementById(entryElementId(neighborId))?.focus();
  }

  return (
    <li ref={entryRef} id={entryElementId(mark.id)} tabIndex={-1} className="mark-entry">
      {first === undefined ? (
        <p className="mark-without-lines">
          {time} {withoutLines}
        </p>
      ) : (
        <button type="button" className="mark-link" onClick={() => showSegment(first.id, first.startMs)}>
          {time}{" "}
          {lines.map((line) => (
            <MarkedLine key={line.id} line={line} />
          ))}
        </button>
      )}
      <RemoveMarkButton
        label={`Remove mark at ${clickedAt}`}
        remove={() => api.removeMark(mark.id)}
        onRemoved={focusNeighbor}
        onFailed={setRemoveError}
      />
      {removeError !== null && (
        <p className="field-error" role="alert">
          {removeError}
        </p>
      )}
    </li>
  );
}

function MarkedLine({ line }: { line: TranscriptSegment }) {
  return (
    <span className="mark-line">
      <span className={`speaker speaker-${line.source}`}>{speakerName(line) ?? speakerLabel[line.source]}</span>{" "}
      <time className="segment-time">{formatOffset(line.startMs)}</time> <span className="mark-text">{line.text}</span>{" "}
    </span>
  );
}
