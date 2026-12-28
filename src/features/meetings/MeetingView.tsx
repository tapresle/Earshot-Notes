import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { api, errorMessage, type MeetingDetail, type SearchMatch } from "../../lib/api";
import { isTyping } from "../../lib/isTyping";
import { ChatPanel } from "../chat/ChatPanel";
import { useChat } from "../chat/useChat";
import { MarksPanel } from "../marks/MarksPanel";
import { Notepad, type NotepadHandle } from "../notepad/Notepad";
import { ExportMeetingButton } from "../export/ExportBar";
import { RecordingControls } from "../recording/RecordingControls";
import type { StartOutcome } from "../recording/startRecording";
import { useOpenTranscript } from "../transcript/OpenTranscriptProvider";
import { SummarizeButton } from "../summary/SummarizeButton";
import { useSummaryDraft } from "../summary/summaryDrafts";
import { SummaryPanel } from "../summary/SummaryPanel";
import { useSummary } from "../summary/useSummary";
import { VoiceGroupsNote } from "./VoiceGroupsNote";

interface MeetingViewProps {
  meetingId: number;
  recordingMeetingId: number | null;
  onRecordingChange: (meetingId: number | null) => void;
  recordingStart?: Promise<StartOutcome>;
  onRecordingStartShown?: () => void;
  match: SearchMatch | null;
  onMatchShown: () => void;
  onRenamed: (id: number, title: string) => void;
  onDelete: (id: number, title: string) => void;
}

type LoadState = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; meeting: MeetingDetail };

export function MeetingView({
  meetingId,
  recordingMeetingId,
  onRecordingChange,
  recordingStart,
  onRecordingStartShown,
  match,
  onMatchShown,
  onRenamed,
  onDelete,
}: MeetingViewProps) {
  const [state, setState] = useState<LoadState>({ kind: "loading" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let cancelled = false;
    api
      .getMeeting(meetingId)
      .then((meeting) => !cancelled && setState({ kind: "ready", meeting }))
      .catch((error) => !cancelled && setState({ kind: "error", message: errorMessage(error) }));
    return () => {
      cancelled = true;
    };
  }, [meetingId, attempt]);

  if (state.kind === "loading") {
    return <p className="empty-hint">Loading meeting…</p>;
  }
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
    <LoadedMeeting
      meeting={state.meeting}
      recordingMeetingId={recordingMeetingId}
      onRecordingChange={onRecordingChange}
      recordingStart={recordingStart}
      onRecordingStartShown={onRecordingStartShown}
      match={match}
      onMatchShown={onMatchShown}
      onRenamed={onRenamed}
      onDelete={onDelete}
    />
  );
}

type Tab = "notes" | "summary" | "chat" | "marks";

function LoadedMeeting({
  meeting,
  recordingMeetingId,
  onRecordingChange,
  recordingStart,
  onRecordingStartShown,
  match,
  onMatchShown,
  onRenamed,
  onDelete,
}: Omit<MeetingViewProps, "meetingId"> & { meeting: MeetingDetail }) {
  const [unsavedSummary] = useSummaryDraft(meeting.id);
  const [tab, setTab] = useState<Tab>(unsavedSummary ? "summary" : "notes");
  const [followedMatch, setFollowedMatch] = useState<SearchMatch | null>(null);
  if (match !== followedMatch) {
    setFollowedMatch(match);
    if (match?.place === "notes" || match?.place === "summary") setTab(match.place);
  }
  const { marks, marksError } = useOpenTranscript();
  const hasMarksTab = marks.length > 0 || marksError !== null;
  if (tab === "marks" && !hasMarksTab) setTab("notes");
  const summary = useSummary(meeting.id, () => setTab("summary"));
  const chat = useChat(meeting.id);
  const notepad = useRef<NotepadHandle>(null);
  const notesTab = useRef<HTMLButtonElement>(null);
  const focusNotesTab = useCallback(() => notesTab.current?.focus(), []);

  useEffect(() => {
    if (match === null || match.place === "transcript") return;
    if (match.place === "notes" && !isTyping()) notepad.current?.select(match.passage);
    onMatchShown();
  }, [match, onMatchShown]);

  function showNotes(passage: string) {
    flushSync(() => setTab("notes"));
    notepad.current?.select(passage);
  }

  const tabButton = (id: Tab, label: string) => (
    <button
      ref={id === "notes" ? notesTab : undefined}
      type="button"
      role="tab"
      id={`tab-${id}`}
      aria-selected={tab === id}
      aria-controls={`panel-${id}`}
      className="tab"
      onClick={() => setTab(id)}
    >
      {label}
    </button>
  );

  return (
    <article className="meeting-view">
      <header className="meeting-header">
        <TitleField meeting={meeting} onRenamed={onRenamed} />
        <ExportMeetingButton meetingId={meeting.id} />
        <button type="button" className="button subtle danger" onClick={() => onDelete(meeting.id, meeting.title)}>
          Delete
        </button>
      </header>
      <VoiceGroupsNote meetingId={meeting.id} initialError={meeting.voiceGroupsError} />
      <div role="tablist" aria-label="Meeting views" className="tabs">
        {tabButton("notes", "My notes")}
        {tabButton("summary", "Summary")}
        {tabButton("chat", "Chat")}
        {hasMarksTab && tabButton("marks", "Marks")}
      </div>
      <div role="tabpanel" id="panel-notes" aria-labelledby="tab-notes" className="tab-panel" hidden={tab !== "notes"}>
        <Notepad ref={notepad} meetingId={meeting.id} initialMarkdown={meeting.notesMarkdown} />
      </div>
      <div
        role="tabpanel"
        id="panel-summary"
        aria-labelledby="tab-summary"
        className="tab-panel"
        hidden={tab !== "summary"}
      >
        <SummaryPanel state={summary} recording={recordingMeetingId === meeting.id} shown={tab === "summary"} />
      </div>
      <div role="tabpanel" id="panel-chat" aria-labelledby="tab-chat" className="tab-panel" hidden={tab !== "chat"}>
        <ChatPanel
          state={chat}
          model={summary.model}
          shown={tab === "chat"}
          onModelReady={summary.setModel}
          onShowNotes={showNotes}
        />
      </div>
      {hasMarksTab && (
        <div role="tabpanel" id="panel-marks" aria-labelledby="tab-marks" className="tab-panel" hidden={tab !== "marks"}>
          <MarksPanel onClosedWithFocus={focusNotesTab} />
        </div>
      )}
      <footer className="meeting-footer">
        <RecordingControls
          meetingId={meeting.id}
          recordingMeetingId={recordingMeetingId}
          onRecordingChange={onRecordingChange}
          start={recordingStart}
          onStartShown={onRecordingStartShown}
        />
        <SummarizeButton
          state={summary}
          recording={recordingMeetingId === meeting.id}
          onStarted={() => setTab("summary")}
        />
      </footer>
    </article>
  );
}

function TitleField({ meeting, onRenamed }: { meeting: MeetingDetail; onRenamed: MeetingViewProps["onRenamed"] }) {
  const [field, setField] = useState({ value: meeting.title, saved: meeting.title });
  const [error, setError] = useState<string | null>(null);
  const setTitle = (value: string) => setField((current) => ({ ...current, value }));

  useEffect(() => {
    const unlisten = api.onSummaryDone(({ meetingId, title }) => {
      if (meetingId !== meeting.id || !title) return;
      setField((current) => ({ value: current.value === current.saved ? title : current.value, saved: title }));
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [meeting.id]);

  async function commit() {
    const { value: title, saved } = field;
    if (title === saved) return;
    try {
      const stored = await api.renameMeeting(meeting.id, title);
      setField({ value: stored, saved: stored });
      setError(null);
      onRenamed(meeting.id, stored);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <div className="title-field">
      <label htmlFor="meeting-title" className="sr-only">
        Meeting title
      </label>
      <input
        id="meeting-title"
        className="title-input"
        value={field.value}
        onChange={(event) => setTitle(event.target.value)}
        onBlur={() => void commit()}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape") setTitle(field.saved);
        }}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? "meeting-title-error" : undefined}
      />
      {error && (
        <p id="meeting-title-error" className="field-error">
          {error}
        </p>
      )}
    </div>
  );
}
