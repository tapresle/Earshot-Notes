import { useEffect, useRef, useState, type RefObject } from "react";
import { api, type SearchMatch, type Source, type TranscriptPreview, type TranscriptSegment } from "../../lib/api";
import { isTyping } from "../../lib/isTyping";
import { isMarked } from "../marks/isMarked";
import { formatOffset } from "./formatOffset";
import { isNearBottom } from "./nearBottom";
import { useOpenTranscript } from "./OpenTranscriptProvider";
import { EditLineDialog } from "./EditLineDialog";
import { RenameSpeakerDialog } from "./RenameSpeakerDialog";
import { showSegment } from "./showSegment";
import { speakerName } from "./speakerColors";
import { speakerLabel } from "./speakerLabel";
import { LineText, TranscriptLine } from "./TranscriptLine";

interface TranscriptPanelProps {
  meetingId: number | null;
  recording: boolean;
  match: SearchMatch | null;
  onMatchShown: () => void;
}

type Previews = Partial<Record<Source, TranscriptPreview>>;

function withPreview(current: Previews, preview: TranscriptPreview): Previews {
  const next = { ...current };
  if (preview.text) next[preview.source] = preview;
  else delete next[preview.source];
  return next;
}

export function TranscriptPanel({ meetingId, recording, match, onMatchShown }: TranscriptPanelProps) {
  const panelRef = useRef<HTMLElement>(null);
  const [colorSpeakers, setColorSpeakers] = useState(false);
  const [editing, setEditing] = useState<TranscriptSegment | null>(null);
  const { showChangedLines, readTranscriptAgain } = useOpenTranscript();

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
          onEdit={setEditing}
        />
      )}
      {editing !== null && (
        <EditLineDialog
          line={editing}
          onSaved={(line) => showChangedLines([line])}
          onVocabularyChanged={readTranscriptAgain}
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
  onEdit,
}: Omit<TranscriptPanelProps, "meetingId"> & {
  meetingId: number;
  colorSpeakers: boolean;
  panelRef: RefObject<HTMLElement | null>;
  onEdit: (segment: TranscriptSegment) => void;
}) {
  const { segments, colors, load, retryTranscript, showChangedLines, marks, marksError, readMarksAgain } =
    useOpenTranscript();
  const [previews, setPreviews] = useState<Previews>({});
  const [systemAudioAllowed, setSystemAudioAllowed] = useState(false);
  const [following, setFollowing] = useState(true);
  const [renaming, setRenaming] = useState<string | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const unlisten = api.onTranscriptPreview((preview) => {
      if (preview.meetingId === meetingId) setPreviews((p) => withPreview(p, preview));
    });
    unlisten.catch((error: unknown) => console.error("couldn't subscribe to the transcript preview", error));
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [meetingId]);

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
    if (load.kind !== "ready" || match?.place !== "transcript") return;
    showSegment(match.segmentId, match.startMs, !isTyping());
    onMatchShown();
  }, [load.kind, match, onMatchShown]);

  if (load.kind === "loading") return <p className="empty-hint">Loading transcript…</p>;
  if (load.kind === "error") {
    return (
      <div className="inline-error" role="alert">
        <p>{load.message}</p>
        <button type="button" className="button" onClick={retryTranscript}>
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
          onRenamed={showChangedLines}
          onClose={() => setRenaming(null)}
        />
      )}
    </>
  );
}
