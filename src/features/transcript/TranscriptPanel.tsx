import { useEffect, useRef, useState, type RefObject } from "react";
import { api, errorMessage, type SearchMatch, type Source, type TranscriptPreview, type TranscriptSegment } from "../../lib/api";
import { isTyping } from "../../lib/isTyping";
import { isMarked } from "../marks/isMarked";
import { useMarks } from "../marks/useMarks";
import { formatOffset } from "./formatOffset";
import { isNearBottom } from "./nearBottom";
import { EditLineDialog } from "./EditLineDialog";
import { RenameSpeakerDialog } from "./RenameSpeakerDialog";
import { showSegment } from "./showSegment";
import { speakerName, withSpeakers, type SpeakerColors } from "./speakerColors";
import { speakerLabel } from "./speakerLabel";
import { LineText, TranscriptLine } from "./TranscriptLine";

interface TranscriptPanelProps {
  meetingId: number | null;
  recording: boolean;
  match: SearchMatch | null;
  onMatchShown: () => void;
}

type LoadState = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready" };

type TranscriptChange = { kind: "line"; line: TranscriptSegment } | { kind: "vocabulary" };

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

function mergeLive(current: Transcript, segment: TranscriptSegment, removed: ReadonlySet<number>): Transcript {
  const wouldUndoAnEdit = !segment.edited && current.segments.some((s) => s.id === segment.id && s.edited);
  return wouldUndoAnEdit ? current : merge(current, [segment], removed);
}

export function TranscriptPanel({ meetingId, recording, match, onMatchShown }: TranscriptPanelProps) {
  const panelRef = useRef<HTMLElement>(null);
  const [colorSpeakers, setColorSpeakers] = useState(false);
  const [editing, setEditing] = useState<TranscriptSegment | null>(null);
  const [change, setChange] = useState<TranscriptChange | null>(null);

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
          change={change}
          onEdit={setEditing}
        />
      )}
      {editing !== null && (
        <EditLineDialog
          line={editing}
          onSaved={(line) => setChange({ kind: "line", line })}
          onVocabularyChanged={() => setChange({ kind: "vocabulary" })}
          onClose={() => setEditing(null)}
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
  change,
  onEdit,
}: Omit<TranscriptPanelProps, "meetingId"> & {
  meetingId: number;
  colorSpeakers: boolean;
  panelRef: RefObject<HTMLElement | null>;
  change: TranscriptChange | null;
  onEdit: (segment: TranscriptSegment) => void;
}) {
  const [{ segments, colors }, setTranscript] = useState<Transcript>(EMPTY);
  const { marks, marksError, readMarksAgain } = useMarks(meetingId);
  const [previews, setPreviews] = useState<Previews>({});
  const [state, setState] = useState<LoadState>({ kind: "loading" });
  const [attempt, setAttempt] = useState(0);
  const [systemAudioAllowed, setSystemAudioAllowed] = useState(false);
  const [following, setFollowing] = useState(true);
  const [renaming, setRenaming] = useState<string | null>(null);
  const shownChange = useRef(change);
  const endRef = useRef<HTMLDivElement>(null);
  const removedRef = useRef(new Set<number>());

  useEffect(() => {
    let cancelled = false;
    const stops: (() => void)[] = [];
    const removed = new Set<number>();
    removedRef.current = removed;

    Promise.all([
      api.onTranscriptSegment((segment) => {
        if (!cancelled && segment.meetingId === meetingId) setTranscript((s) => mergeLive(s, segment, removed));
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
    if (change === null || shownChange.current === change) return;
    shownChange.current = change;
    if (change.kind === "line") {
      if (change.line.meetingId === meetingId) setTranscript((s) => merge(s, [change.line], removedRef.current));
      return;
    }
    api
      .listTranscript(meetingId)
      .then((loaded) => setTranscript((s) => merge(s, loaded, removedRef.current)))
      .catch((error) => setState({ kind: "error", message: errorMessage(error) }));
  }, [meetingId, change]);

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
      {marksError !== null && (
        <div className="inline-error" role="alert">
          <p>Marked lines can't be shown. {marksError}</p>
          <button type="button" className="button" onClick={readMarksAgain}>
            Try again
          </button>
        </div>
      )}
      <ol className="transcript" aria-live="polite">
        {segments.map((segment) => (
          <TranscriptLine
            key={segment.id}
            segment={segment}
            marked={isMarked(marks, segment.startMs, segment.endMs)}
            colors={colorSpeakers ? colors : null}
            onRename={setRenaming}
            onEdit={onEdit}
          />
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
                <LineText text={preview.text} marked={isMarked(marks, preview.startMs, Infinity)} />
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
