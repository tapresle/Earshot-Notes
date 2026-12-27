import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { api, errorMessage, type SearchMatch } from "./lib/api";
import { MeetingList } from "./features/meetings/MeetingList";
import { LoadMore } from "./features/meetings/LoadMore";
import { useMeetingList } from "./features/meetings/useMeetingList";
import { SearchField } from "./features/meetings/SearchField";
import { useDebounced } from "./features/meetings/useDebounced";
import { MeetingView } from "./features/meetings/MeetingView";
import { OpenTranscriptProvider } from "./features/transcript/OpenTranscriptProvider";
import { TranscriptPanel } from "./features/transcript/TranscriptPanel";
import { ExportSelectionBar, SaveStatusText, useFolderExport, useMeetingExport } from "./features/export/ExportBar";
import { DeleteMeetingDialog, type DeleteMeetingDialogHandle } from "./features/meetings/DeleteMeetingDialog";
import { startRecording, type StartOutcome } from "./features/recording/startRecording";
import { SettingsView } from "./features/settings/SettingsView";
import { SetupChecklist } from "./features/setup/SetupChecklist";
import { ModelDownloadsProvider } from "./features/models/modelDownloads";
import { SummaryDraftsProvider } from "./features/summary/summaryDrafts";
import { select, type Selection } from "./features/meetings/selection";
import "./styles.css";

type View = "meetings" | "settings" | "setup";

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
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [recordingMeetingId, setRecordingMeetingId] = useState<number | null>(null);
  const [newRecording, setNewRecording] = useState<{ meetingId: number; start: Promise<StartOutcome> } | null>(null);
  const [selection, setSelection] = useState<Selection>({ ids: [], anchor: null });
  const [openedMatch, setOpenedMatch] = useState<SearchMatch | null>(null);
  const [view, setView] = useState<View>("meetings");
  const [deleting, setDeleting] = useState<{ id: number; title: string } | null>(null);
  const deleteDialog = useRef<DeleteMeetingDialogHandle>(null);
  const folderExport = useFolderExport();
  const meetingExport = useMeetingExport();
  const renameInList = useCallback(
    (id: number, title: string) => updateMeetings((all) => all.map((m) => (m.id === id ? { ...m, title } : m))),
    [updateMeetings],
  );

  useEffect(() => {
    api
      .setupComplete()
      .then((complete) => !complete && setView("setup"))
      .catch((error) => console.error("couldn't read the setup state", error));
  }, []);

  useEffect(() => {
    const unlisten = api.onSummaryDone(({ meetingId, title }) => {
      if (title) renameInList(meetingId, title);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [renameInList]);

  useEffect(() => {
    api
      .activeRecording()
      .then((id) => setRecordingMeetingId(id ?? null))
      .catch((error) => {
        console.error("couldn't read the active recording", error);
        setRecordingMeetingId(null);
      });
  }, []);

  const meetings = list.kind === "ready" ? list.meetings : [];
  const shown = useRef({ view, selectedId, meetings });
  useLayoutEffect(() => {
    shown.current = { view, selectedId, meetings };
  });
  const openRequest = useRef(0);

  const showMeeting = useCallback((id: number, match: SearchMatch | null = null) => {
    openRequest.current++;
    setSelectedId(id);
    setSelection({ ids: [id], anchor: id });
    setOpenedMatch(match);
    setView("meetings");
  }, []);
  const matchShown = useCallback(() => setOpenedMatch(null), []);

  const openMeeting = useCallback(
    (meetingId: number) => {
      const request = ++openRequest.current;
      const before = shown.current;
      api
        .getMeeting(meetingId)
        .then((meeting) => {
          const now = shown.current;
          if (request !== openRequest.current || now.view !== before.view || now.selectedId !== before.selectedId) {
            return;
          }
          if (!now.meetings.some((m) => m.id === meeting.id)) {
            updateMeetings((all) => (all.some((m) => m.id === meeting.id) ? all : [meeting, ...all]));
            setSearch("");
          }
          showMeeting(meeting.id);
        })
        .catch((error) => console.error("couldn't open the meeting from the menu bar", meetingId, error));
    },
    [updateMeetings, showMeeting],
  );

  useEffect(() => {
    const unlisten = api.onRecordingChanged(({ meetingId }) => {
      setRecordingMeetingId(meetingId);
      if (meetingId === null || meetingId === shown.current.selectedId) return;
      openMeeting(meetingId);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [openMeeting]);

  useEffect(() => {
    const unlisten = api.onMeetingOpen(({ meetingId }) => {
      const now = shown.current;
      if (now.view === "meetings" && now.selectedId === meetingId && now.meetings.some((m) => m.id === meetingId)) {
        return;
      }
      openMeeting(meetingId);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, [openMeeting]);

  async function createMeeting() {
    setCreating(true);
    setCreateError(null);
    try {
      const [meeting, record] = await Promise.all([
        api.createMeeting(),
        api.recordNewMeetings().catch((error) => {
          console.error("couldn't read whether to record new meetings", error);
          return false;
        }),
      ]);
      const start = record && recordingMeetingId === null ? recordNewMeeting(meeting.id) : null;
      updateMeetings((all) => [meeting, ...all]);
      setNewRecording(start && { meetingId: meeting.id, start });
      setSearch("");
      showMeeting(meeting.id);
    } catch (error) {
      setCreateError(errorMessage(error));
    } finally {
      setCreating(false);
    }
  }

  function recordNewMeeting(meetingId: number): Promise<StartOutcome> {
    const start = startRecording(meetingId);
    void start.then((outcome) => {
      if (outcome.ok) setRecordingMeetingId(meetingId);
    });
    return start;
  }

  function confirmDelete(id: number, title: string) {
    flushSync(() => setDeleting({ id, title }));
    deleteDialog.current?.open();
  }

  function removeMeeting(id: number) {
    updateMeetings((all) => all.filter((m) => m.id !== id));
    setSelectedId((open) => (open === id ? null : open));
    setSelection((current) => ({
      ids: current.ids.filter((selected) => selected !== id),
      anchor: current.anchor === id ? null : current.anchor,
    }));
  }

  return (
    <div className={view === "meetings" ? "app-shell" : "app-shell is-wide"}>
      <MeetingList
        meetings={meetings}
        selectedId={selectedId}
        selectedIds={selection.ids}
        recordingMeetingId={recordingMeetingId}
        onSelect={(id, mode) => {
          if (mode === "single") return showMeeting(id);
          const current = selection.ids.length > 0 || selectedId === null ? selection : { ids: [selectedId], anchor: selectedId };
          setSelection(select(meetings.map((m) => m.id), current, id, mode));
        }}
        onOpenMatch={showMeeting}
        onExport={(ids) => {
          const [first, ...others] = ids;
          void (first !== undefined && others.length === 0 ? meetingExport.exportMeeting(first) : folderExport.exportTo(ids));
        }}
        onDelete={confirmDelete}
        onCreate={() => void createMeeting()}
        creating={creating}
        search={
          <SearchField
            value={search}
            onChange={(value) => {
              setSearch(value);
              setSelection({ ids: selectedId === null ? [] : [selectedId], anchor: selectedId });
            }}
          />
        }
        searchResult={list.kind === "ready" ? list.search : undefined}
        emptyHint={query === "" ? undefined : `No meetings match “${query}”.`}
        listEnd={
          list.kind === "ready" && (
            <LoadMore
              hasMore={list.next !== null}
              loading={list.loadingMore}
              error={list.moreError}
              onLoadMore={loadMore}
            />
          )
        }
        footer={
          <>
            {meetingExport.status.kind !== "idle" && (
              <div className="export-bar">
                <SaveStatusText status={meetingExport.status} />
              </div>
            )}
            <ExportSelectionBar
              folderExport={folderExport}
              selectedIds={selection.ids}
              onClearSelection={() => setSelection({ ids: selectedId === null ? [] : [selectedId], anchor: selectedId })}
            />
            <button
              type="button"
              className="button subtle settings-button"
              aria-current={view === "settings" ? "page" : undefined}
              onClick={() => setView("settings")}
            >
              Settings
            </button>
          </>
        }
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
          {view === "meetings" && list.kind === "error" && (
            <div className="inline-error" role="alert">
              <p>{list.message}</p>
              <button
                type="button"
                className="button"
                onClick={reload}
              >
                Try again
              </button>
            </div>
          )}
          {view === "meetings" &&
            list.kind === "ready" &&
            (selectedId === null ? (
              <div className="empty-state">
                <h1>{meetings.length === 0 && query === "" ? "Start your first meeting" : "Pick a meeting"}</h1>
                <p>Take notes while the app transcribes on this device. Earshot Notes never sends your meetings anywhere.</p>
              </div>
            ) : (
              <MeetingView
                key={selectedId}
                meetingId={selectedId}
                recordingMeetingId={recordingMeetingId}
                onRecordingChange={setRecordingMeetingId}
                recordingStart={newRecording?.meetingId === selectedId ? newRecording.start : undefined}
                match={openedMatch}
                onMatchShown={matchShown}
                onRecordingStartShown={() => setNewRecording(null)}
                onRenamed={renameInList}
                onDelete={confirmDelete}
              />
            ))}
        </main>

        {deleting && (
          <DeleteMeetingDialog
            ref={deleteDialog}
            key={deleting.id}
            meetingId={deleting.id}
            title={meetings.find((m) => m.id === deleting.id)?.title ?? deleting.title}
            onDeleted={(id) => {
              removeMeeting(id);
              setDeleting(null);
            }}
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
