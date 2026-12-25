import type { Mark, TranscriptSegment } from "../../lib/api";
import { formatOffset } from "../transcript/formatOffset";
import { useOpenTranscript } from "../transcript/OpenTranscriptProvider";
import { speakerName } from "../transcript/speakerColors";
import { speakerLabel } from "../transcript/speakerLabel";
import type { TranscriptLoad } from "../transcript/useTranscript";
import { isMarked } from "./isMarked";

const NO_LINES: Record<TranscriptLoad["kind"], string> = {
  loading: "Loading transcript…",
  error: "The lines can't be shown.",
  ready: "No speech near this mark.",
};

export function MarksPanel() {
  const { marks, marksError, readMarksAgain, segments, load } = useOpenTranscript();

  return (
    <>
      {marksError !== null && (
        <div className="inline-error" role="alert">
          <p>Marks can't be shown. {marksError}</p>
          <button type="button" className="button" onClick={readMarksAgain}>
            Try again
          </button>
        </div>
      )}
      <ol className="marks">
        {marks.map((mark) => (
          <MarkEntry
            key={mark.id}
            mark={mark}
            lines={segments.filter((line) => isMarked([mark], line.startMs, line.endMs))}
            withoutLines={NO_LINES[load.kind]}
          />
        ))}
      </ol>
    </>
  );
}

interface MarkEntryProps {
  mark: Mark;
  lines: TranscriptSegment[];
  withoutLines: string;
}

function MarkEntry({ mark, lines, withoutLines }: MarkEntryProps) {
  return (
    <li className="mark-entry">
      <time className="mark-time">{formatOffset(mark.toMs)}</time>{" "}
      {lines.length === 0 && <span className="mark-line mark-without-lines">{withoutLines}</span>}
      {lines.map((line) => (
        <MarkedLine key={line.id} line={line} />
      ))}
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
