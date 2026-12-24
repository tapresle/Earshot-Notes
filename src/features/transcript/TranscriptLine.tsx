import type { TranscriptSegment } from "../../lib/api";
import { formatOffset } from "./formatOffset";
import { segmentElementId } from "./showSegment";
import { speakerName, type SpeakerColors } from "./speakerColors";
import { speakerLabel } from "./speakerLabel";

interface TranscriptLineProps {
  segment: TranscriptSegment;
  colors: SpeakerColors | null;
  onRename: (name: string) => void;
  onEdit: (segment: TranscriptSegment) => void;
}

export function TranscriptLine({ segment, colors, onRename, onEdit }: TranscriptLineProps) {
  const time = formatOffset(segment.startMs);
  return (
    <li
      id={segmentElementId(segment.id)}
      data-start-ms={segment.startMs}
      tabIndex={-1}
      className="transcript-segment"
    >
      <span className={labelClass(segment, colors)}>
        <SpeakerLabel segment={segment} onRename={onRename} /> <time className="segment-time">{time}</time>
        {segment.edited && <span className="segment-time"> Edited</span>}
      </span>
      <button type="button" className="segment-edit" aria-label={`Edit line at ${time}`} onClick={() => onEdit(segment)}>
        Edit
      </button>
      <p>{segment.text}</p>
    </li>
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
