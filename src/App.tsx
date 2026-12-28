import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { api } from "./lib/api";
import { MeetingSidebar } from "./features/meetings/MeetingSidebar";
import { useMeetingList } from "./features/meetings/useMeetingList";
import { useDebounced } from "./features/meetings/useDebounced";
import { MeetingView } from "./features/meetings/MeetingView";
import { useNewMeeting } from "./features/meetings/useNewMeeting";
import { useOpenMeeting } from "./features/meetings/useOpenMeeting";
import { OpenTranscriptProvider } from "./features/transcript/OpenTranscriptProvider";
import { TranscriptPanel } from "./features/transcript/TranscriptPanel";
import { DeleteMeetingDialog, type DeleteMeetingDialogHandle } from "./features/meetings/DeleteMeetingDialog";
import { useRecordingMeeting } from "./features/recording/useRecordingMeeting";
import { SettingsView } from "./features/settings/SettingsView";
import { SetupChecklist } from "./features/setup/SetupChecklist";
import { ModelDownloadsProvider } from "./features/models/modelDownloads";
import { SummaryDraftsProvider } from "./features/summary/summaryDrafts";
import "./styles.css";

const SEARCH_DELAY_MS = 200;

export default function App() {
  return (
    <ModelDownloadsProvider>
      <SummaryDraftsProvider>
        <AppShell />
      </SummaryDraftsProvider>
    </ModelDownloadsProvider>
  );
}

function AppShell() {
  const [search, setSearch] = useState("");
  const query = useDebounced(search.trim(), SEARCH_DELAY_MS);
  const { list, reload, loadMore, update: updateMeetings } = useMeetingList(query);
  const meetings = list.kind === "ready" ? list.meetings : [];
  const navigation = useOpenMeeting({ meetings, updateMeetings, setSearch });
  const { view, setView, selectedId, openedMatch, matchShown } = navigation;
  const { recordingMeetingId, setRecordingMeetingId } = useRecordingMeeting(navigation);
  const { creating, createError, createMeeting, newRecording, newRecordingShown } = useNewMeeting({
    recordingMeetingId,
    onRecordingStarted: setRecordingMeetingId,
    onCreated: (meeting) => {
      updateMeetings((all) => [meeting, ...all]);
      setSearch("");
      navigation.showMeeting(meeting.id);
    },
  });
  const [deleting, setDeleting] = useState<{ id: number; title: string } | null>(null);
  const deleteDialog = useRef<DeleteMeetingDialogHandle>(null);

  const renameInList = useCallback(
    (id: number, title: string) => updateMeetings((all) => all.map((m) => (m.id === id ? { ...m, title } : m))),
    [updateMeetings],
  );

  useEffect(() => {
    const unlisten = api.onSummaryDone(({ meetingId, title }) => {
      if (title) renameInList(meetingId, title);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [renameInList]);

  function confirmDelete(id: number, title: string) {
    flushSync(() => setDeleting({ id, title }));
    deleteDialog.current?.open();
  }

  function removeDeletedMeeting(id: number) {
    updateMeetings((all) => all.filter((m) => m.id !== id));
    navigation.closeDeletedMeeting(id);
    setDeleting(null);
  }

  return (
    <div className={view === "meetings" ? "app-shell" : "app-shell is-wide"}>
      <MeetingSidebar
        list={list}
        onLoadMore={loadMore}
        navigation={navigation}
        recordingMeetingId={recordingMeetingId}
        search={search}
        onSearch={setSearch}
        query={query}
        creating={creating}
        onCreate={() => void createMeeting()}
        onDelete={confirmDelete}
      />

      <OpenTranscriptProvider meetingId={view === "meetings" ? selectedId : null}>
        <main className="workspace">
          {createError && (
            <p className="inline-error" role="alert">
              Couldn't create the meeting. {createError}
            </p>
          )}
          {view === "settings" && (
            <SettingsView
              recording={recordingMeetingId !== null}
              onShowSetup={() => setView("setup")}
              onMeetingsRestored={reload}
            />
          )}
          {view === "setup" && (
            <SetupChecklist onOpenSettings={() => setView("settings")} onFinish={() => setView("meetings")} />
          )}
          {view === "meetings" && list.kind === "loading" && <p className="empty-hint">Loading meetings…</p>}
          {view === "meetings" && list.kind === "error" && <ListError message={list.message} onRetry={reload} />}
          {view === "meetings" && list.kind === "ready" && selectedId === null && (
            <NoOpenMeeting noMeetingsYet={meetings.length === 0 && query === ""} />
          )}
          {view === "meetings" && list.kind === "ready" && selectedId !== null && (
            <MeetingView
              key={selectedId}
              meetingId={selectedId}
              recordingMeetingId={recordingMeetingId}
              onRecordingChange={setRecordingMeetingId}
              recordingStart={newRecording?.meetingId === selectedId ? newRecording.start : undefined}
              match={openedMatch}
              onMatchShown={matchShown}
              onRecordingStartShown={newRecordingShown}
              onRenamed={renameInList}
              onDelete={confirmDelete}
            />
          )}
        </main>

        {deleting && (
          <DeleteMeetingDialog
            ref={deleteDialog}
            key={deleting.id}
            meetingId={deleting.id}
            title={meetings.find((m) => m.id === deleting.id)?.title ?? deleting.title}
            onDeleted={removeDeletedMeeting}
            onClose={() => setDeleting(null)}
          />
        )}

        {view === "meetings" && (
          <TranscriptPanel
            meetingId={selectedId}
            recording={selectedId !== null && selectedId === recordingMeetingId}
            match={openedMatch}
            onMatchShown={matchShown}
          />
        )}
      </OpenTranscriptProvider>
    </div>
  );
}

function ListError({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="inline-error" role="alert">
      <p>{message}</p>
      <button type="button" className="button" onClick={onRetry}>
        Try again
      </button>
    </div>
  );
}

function NoOpenMeeting({ noMeetingsYet }: { noMeetingsYet: boolean }) {
  return (
    <div className="empty-state">
      <h1>{noMeetingsYet ? "Start your first meeting" : "Pick a meeting"}</h1>
      <p>Take notes while the app transcribes on this device. Earshot Notes never sends your meetings anywhere.</p>
    </div>
  );
}
