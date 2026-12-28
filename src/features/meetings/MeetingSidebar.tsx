import { ExportSelectionBar, SaveStatusText, useFolderExport, useMeetingExport } from "../export/ExportBar";
import { LoadMore } from "./LoadMore";
import { MeetingList } from "./MeetingList";
import { SearchField } from "./SearchField";
import { select, type SelectMode } from "./selection";
import type { MeetingListState } from "./useMeetingList";
import type { OpenMeeting } from "./useOpenMeeting";

interface MeetingSidebarProps {
  list: MeetingListState;
  onLoadMore: () => void;
  navigation: Pick<
    OpenMeeting,
    "view" | "setView" | "selectedId" | "selection" | "setSelection" | "selectOnlyOpenMeeting" | "showMeeting"
  >;
  recordingMeetingId: number | null;
  search: string;
  onSearch: (search: string) => void;
  query: string;
  creating: boolean;
  onCreate: () => void;
  onDelete: (id: number, title: string) => void;
}

export function MeetingSidebar({
  list,
  onLoadMore,
  navigation,
  recordingMeetingId,
  search,
  onSearch,
  query,
  creating,
  onCreate,
  onDelete,
}: MeetingSidebarProps) {
  const folderExport = useFolderExport();
  const meetingExport = useMeetingExport();
  const { view, setView, selectedId, selection, setSelection, selectOnlyOpenMeeting, showMeeting } = navigation;
  const meetings = list.kind === "ready" ? list.meetings : [];

  function selectMeeting(id: number, mode: SelectMode) {
    if (mode === "single") return showMeeting(id);
    const current = selection.ids.length > 0 || selectedId === null ? selection : { ids: [selectedId], anchor: selectedId };
    setSelection(select(meetings.map((m) => m.id), current, id, mode));
  }

  function exportMeetings(ids: number[]) {
    const [first, ...others] = ids;
    void (first !== undefined && others.length === 0 ? meetingExport.exportMeeting(first) : folderExport.exportTo(ids));
  }

  return (
    <MeetingList
      meetings={meetings}
      selectedId={selectedId}
      selectedIds={selection.ids}
      recordingMeetingId={recordingMeetingId}
      onSelect={selectMeeting}
      onOpenMatch={showMeeting}
      onExport={exportMeetings}
      onDelete={onDelete}
      onCreate={onCreate}
      creating={creating}
      search={
        <SearchField
          value={search}
          onChange={(value) => {
            onSearch(value);
            selectOnlyOpenMeeting();
          }}
        />
      }
      searchResult={list.kind === "ready" ? list.search : undefined}
      emptyHint={query === "" ? undefined : `No meetings match “${query}”.`}
      listEnd={
        list.kind === "ready" && (
          <LoadMore hasMore={list.next !== null} loading={list.loadingMore} error={list.moreError} onLoadMore={onLoadMore} />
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
            onClearSelection={selectOnlyOpenMeeting}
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
  );
}
