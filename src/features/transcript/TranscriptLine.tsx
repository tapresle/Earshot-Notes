import { useRef, useState } from "react";
import { api, type TranscriptSegment } from "../../lib/api";
import { RemoveMarkButton } from "../marks/RemoveMarkButton";
import { formatOffset } from "./formatOffset";
import { segmentElementId } from "./showSegment";
import { speakerName, type SpeakerColors } from "./speakerColors";
import { speakerLabel } from "./speakerLabel";

interface TranscriptLineProps {
  segment: TranscriptSegment;
  marked: boolean;
  colors: SpeakerColors | null;
  onRename: (name: string) => void;
  onEdit: (segment: TranscriptSegment) => void;
}

export function TranscriptLine({ segment, marked, colors, onRename, onEdit }: TranscriptLineProps) {
  const lineRef = useRef<HTMLLIElement>(null);
  const [removeError, setRemoveError] = useState<string | null>(null);
  const time = formatOffset(segment.startMs);

  function keepFocusOnLine() {
    setRemoveError(null);
    const focused = document.activeElement;
    if (focused === document.body || lineRef.current?.contains(focused)) lineRef.current?.focus();
  }

  return (
    <li
      ref={lineRef}
      id={segmentElementId(segment.id)}
      data-start-ms={segment.startMs}
      tabIndex={-1}
      className="transcript-segment"
    >
      <span className={labelClass(segment, colors)}>
        <SpeakerLabel segment={segment} onRename={onRename} /> <time className="segment-time">{time}</time>
        {segment.edited && <span className="segment-time"> Edited</span>}
      </span>
      <span className="segment-actions">
        {marked && (
          <RemoveMarkButton
            label={`Remove mark from line at ${time}`}
            remove={() => api.removeMarks(segment.id)}
            onRemoved={keepFocusOnLine}
            onFailed={setRemoveError}
          />
        )}
        <button
          type="button"
          className="segment-action"
          aria-label={`Edit line at ${time}`}
          onClick={() => onEdit(segment)}
        >
          Edit
        </button>
      </span>
      <p>
        <LineText text={segment.text} marked={marked} />
      </p>
      {marked && removeError !== null && (
        <p className="field-error" role="alert">
          {removeError}
        </p>
      )}
    </li>
  );
}

export function LineText({ text, marked }: { text: string; marked: boolean }) {
  if (!marked) return text;
  return (
    <>
      <span className="sr-only">Important: </span>
      <strong>{text}</strong>
    </>
  );
}

function labelClass(segment: TranscriptSegment, colors: SpeakerColors | null): string {
  const name = speakerName(segment);
  const color = name && colors?.get(name);
  return `speaker speaker-${segment.source}${color ? ` speaker-color-${color}` : ""}`;
}

function SpeakerLabel({ segment, onRename }: { segment: TranscriptSegment; onRename: (name: string) => void }) {
  const name = speakerName(segment);
  if (name === null) return speakerLabel[segment.source];
  return (
    <button type="button" className="speaker-name" aria-label={`Rename ${name}`} onClick={() => onRename(name)}>
      {name}
    </button>
  );
}
