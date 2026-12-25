import { type RefObject, useCallback, useLayoutEffect, useRef, useState } from "react";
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

function useFocusOnClose(ref: RefObject<HTMLElement | null>, moveFocus: () => void) {
  useLayoutEffect(() => {
    const closing = ref.current;
    return () => {
      if (closing?.contains(document.activeElement)) moveFocus();
    };
  }, [ref, moveFocus]);
}

export function MarksPanel({ onClosedWithFocus }: { onClosedWithFocus: () => void }) {
  const panelRef = useRef<HTMLDivElement>(null);
  const { marks, marksError, readMarksAgain, segments, load } = useOpenTranscript();

  const focusPanel = useCallback(() => panelRef.current?.focus(), []);
  useFocusOnClose(panelRef, onClosedWithFocus);

  const shownLines = load.kind === "ready" ? segments : [];

  return (
    <div ref={panelRef} tabIndex={-1} className="marks-panel">
      {marksError !== null && (
        <MarksError message={marksError} onRetry={readMarksAgain} onClosedWithFocus={focusPanel} />
      )}
      <ol className="marks">
        {marks.map((mark, index) => (
          <MarkEntry
            key={mark.id}
            mark={mark}
            lines={shownLines.filter((line) => isMarked([mark], line.startMs, line.endMs))}
            withoutLines={NO_LINES[load.kind]}
            neighborId={(marks[index + 1] ?? marks[index - 1])?.id}
          />
        ))}
      </ol>
    </div>
  );
}

interface MarksErrorProps {
  message: string;
  onRetry: () => void;
  onClosedWithFocus: () => void;
}

function MarksError({ message, onRetry, onClosedWithFocus }: MarksErrorProps) {
  const errorRef = useRef<HTMLDivElement>(null);
  useFocusOnClose(errorRef, onClosedWithFocus);

  return (
    <div ref={errorRef} className="inline-error" role="alert">
      <p>Marks can't be shown. {message}</p>
      <button type="button" className="button" onClick={onRetry}>
        Try again
      </button>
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
