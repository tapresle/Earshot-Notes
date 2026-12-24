import { useEffect, useRef, useState, type RefObject } from "react";
import { api, errorMessage, type SearchMatch, type Source, type TranscriptPreview, type TranscriptSegment } from "../../lib/api";
import { isTyping } from "../../lib/isTyping";
import { formatOffset } from "./formatOffset";
import { isNearBottom } from "./nearBottom";
import { RenameSpeakerDialog } from "./RenameSpeakerDialog";
import { segmentElementId, showSegment } from "./showSegment";
import { speakerName, withSpeakers, type SpeakerColors } from "./speakerColors";

const speakerLabel: Record<TranscriptSegment["source"], string> = {
  me: "Me",
  them: "Meeting Participants",
};

function segmentLabel(segment: TranscriptSegment): string {
  return speakerName(segment) ?? speakerLabel[segment.source];
}

function labelClass(segment: TranscriptSegment, colors: SpeakerColors | null): string {
  const name = speakerName(segment);
  const color = name && colors?.get(name);
  return `speaker speaker-${segment.source}${color ? ` speaker-color-${color}` : ""}`;
}

interface TranscriptPanelProps {
  meetingId: number | null;
  recording: boolean;
  match: SearchMatch | null;
  onMatchShown: () => void;
}

type LoadState = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready" };

type Previews = Partial<Record<Source, TranscriptPreview>>;

interface Transcript {
  segments: TranscriptSegment[];
  colors: SpeakerColors;
}

const EMPTY: Transcript = { segments: [], colors: new Map() };

function withPreview(current: Previews, preview: TranscriptPreview): Previews {
  const next = { ...current };
  if (preview.text) next[preview.source] = preview;
  else delete next[preview.source];
  return next;
}

function merge(current: Transcript, incoming: TranscriptSegment[], removed: ReadonlySet<number>): Transcript {
  const byId = new Map(current.segments.map((s) => [s.id, s]));
  for (const segment of incoming) byId.set(segment.id, segment);
  const segments = [...byId.values()]
    .filter((s) => !removed.has(s.id))
    .sort((a, b) => a.startMs - b.startMs || a.id - b.id);
  return { segments, colors: withSpeakers(current.colors, segments) };
}

export function TranscriptPanel({ meetingId, recording, match, onMatchShown }: TranscriptPanelProps) {
  const panelRef = useRef<HTMLElement>(null);
  const [colorSpeakers, setColorSpeakers] = useState(false);

  useEffect(() => {
    api
      .colorSpeakers()
      .then(setColorSpeakers)
      .catch(() => setColorSpeakers(false));
  }, []);

  return (
    <aside ref={panelRef} className="transcript-panel" aria-label="Transcript">
      <h2 className="pane-heading">Transcript</h2>
      {meetingId === null ? (
        <p className="empty-hint">Open a meeting to see its transcript.</p>
      ) : (
        <MeetingTranscript
          key={meetingId}
          meetingId={meetingId}
          recording={recording}
          colorSpeakers={colorSpeakers}
          panelRef={panelRef}
          match={match}
          onMatchShown={onMatchShown}
        />
      )}
    </aside>
  );
}

function MeetingTranscript({
  meetingId,
  recording,
  colorSpeakers,
  panelRef,
  match,
  onMatchShown,
}: Omit<TranscriptPanelProps, "meetingId"> & {
  meetingId: number;
  colorSpeakers: boolean;
  panelRef: RefObject<HTMLElement | null>;
}) {
  const [{ segments, colors }, setTranscript] = useState<Transcript>(EMPTY);
  const [previews, setPreviews] = useState<Previews>({});
  const [state, setState] = useState<LoadState>({ kind: "loading" });
  const [attempt, setAttempt] = useState(0);
  const [systemAudioAllowed, setSystemAudioAllowed] = useState(false);
  const [following, setFollowing] = useState(true);
  const [renaming, setRenaming] = useState<string | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
  const removedRef = useRef(new Set<number>());

  useEffect(() => {
    let cancelled = false;
    const stops: (() => void)[] = [];
    const removed = new Set<number>();
    removedRef.current = removed;

    Promise.all([
      api.onTranscriptSegment((segment) => {
        if (!cancelled && segment.meetingId === meetingId) setTranscript((s) => merge(s, [segment], removed));
      }),
      api.onTranscriptPreview((preview) => {
        if (!cancelled && preview.meetingId === meetingId) setPreviews((p) => withPreview(p, preview));
      }),
      api.onTranscriptRemoved((event) => {
        if (cancelled || event.meetingId !== meetingId) return;
        event.ids.forEach((id) => removed.add(id));
        setTranscript((s) => merge(s, [], removed));
      }),
    ])
      .then((unlisten) => (cancelled ? unlisten.forEach((stop) => stop()) : stops.push(...unlisten)))
      .then(() => api.listTranscript(meetingId))
      .then((loaded) => {
        if (cancelled) return;
        setTranscript((s) => merge(s, loaded ?? [], removed));
        setState({ kind: "ready" });
      })
      .catch((error) => !cancelled && setState({ kind: "error", message: errorMessage(error) }));

    return () => {
      cancelled = true;
      stops.forEach((stop) => stop());
    };
  }, [meetingId, attempt]);

  useEffect(() => {
    api
      .systemAudioPermission()
      .then((permission) => setSystemAudioAllowed(permission === "authorized"))
      .catch(() => setSystemAudioAllowed(false));
  }, [recording]);

  const tentative = Object.values(previews).sort((a, b) => a.startMs - b.startMs);
  const tentativeText = tentative.map((p) => p.text).join("\n");
  const heardThem = segments.some((s) => s.source === "them") || previews.them !== undefined;

  useEffect(() => {
    const panel = panelRef.current;
    if (!panel) return;
    const onScroll = () => setFollowing(isNearBottom(panel));
    panel.addEventListener("scroll", onScroll, { passive: true });
    return () => panel.removeEventListener("scroll", onScroll);
  }, [panelRef]);

  useEffect(() => {
    if (recording && following) endRef.current?.scrollIntoView?.({ block: "end" });
  }, [segments.length, tentativeText, recording, following]);

  useEffect(() => {
    if (state.kind !== "ready" || match?.place !== "transcript") return;
    showSegment(match.segmentId, match.startMs, !isTyping());
    onMatchShown();
  }, [state.kind, match, onMatchShown]);

  if (state.kind === "loading") return <p className="empty-hint">Loading transcript…</p>;
  if (state.kind === "error") {
    return (
      <div className="inline-error" role="alert">
        <p>{state.message}</p>
        <button
          type="button"
          className="button"
          onClick={() => {
            setState({ kind: "loading" });
            setAttempt((n) => n + 1);
          }}
        >
          Try again
        </button>
      </div>
    );
  }

  return (
    <>
      {segments.length === 0 && tentative.length === 0 && (
        <p className="empty-hint">
          {recording
            ? "Listening. Speech appears here as it's spoken."
            : "No transcript yet. Start recording to transcribe this meeting."}
        </p>
      )}
      <ol className="transcript" aria-live="polite">
        {segments.map((segment) => (
          <li
            key={segment.id}
            id={segmentElementId(segment.id)}
            data-start-ms={segment.startMs}
            tabIndex={-1}
            className="transcript-segment"
          >
            <span className={labelClass(segment, colorSpeakers ? colors : null)}>
              <SpeakerLabel segment={segment} onRename={setRenaming} />{" "}
              <time className="segment-time">{formatOffset(segment.startMs)}</time>
            </span>
            <p>{segment.text}</p>
          </li>
        ))}
      </ol>
      {tentative.length > 0 && (
        <ol className="transcript">
          {tentative.map((preview) => (
            <li key={preview.source} className="transcript-segment is-tentative">
              <span className={`speaker speaker-${preview.source}`}>
                {speakerLabel[preview.source]} <time className="segment-time">{formatOffset(preview.startMs)}</time>
              </span>
              <p>
                {preview.text}
                <span className="sr-only"> (still listening)</span>
              </p>
            </li>
          ))}
        </ol>
      )}
      {recording && !systemAudioAllowed && !heardThem && (
        <p className="empty-hint transcript-hint">
          Not seeing the other side? macOS may be blocking system audio. Allow Earshot Notes in System Settings &gt;
          Privacy &amp; Security &gt; Screen &amp; System Audio Recording.
        </p>
      )}
      {recording && !following && (
        <div className="transcript-jump">
          <button type="button" className="button primary" onClick={() => setFollowing(true)}>
            Jump to latest
          </button>
        </div>
      )}
      <div ref={endRef} />
      {renaming !== null && (
        <RenameSpeakerDialog
          meetingId={meetingId}
          name={renaming}
          lines={segments.filter((s) => speakerName(s) === renaming).length}
          otherNames={[...new Set(segments.map(speakerName))].filter(
            (name): name is string => name !== null && name !== renaming,
          )}
          onRenamed={(renamed) => setTranscript((s) => merge(s, renamed, removedRef.current))}
          onClose={() => setRenaming(null)}
        />
      )}
    </>
  );
}

function SpeakerLabel({ segment, onRename }: { segment: TranscriptSegment; onRename: (name: string) => void }) {
  const name = speakerName(segment);
  if (name === null) return segmentLabel(segment);
  return (
    <button type="button" className="speaker-name" aria-label={`Rename ${name}`} onClick={() => onRename(name)}>
      {name}
    </button>
  );
}
