import { type MouseEvent, type ReactNode, useCallback, useState } from "react";
import type { Meeting, SearchMatch } from "../../lib/api";
import { ContextMenu, type MenuItem } from "./ContextMenu";
import { groupByDay } from "./groupByDay";
import { type RowActions, SearchMatches } from "./SearchMatches";
import { type SelectMode, selectMode } from "./selection";
import { NO_SEARCH, type SearchResult } from "./useMeetingList";
import { useToday } from "./useToday";

interface MeetingListProps {
  meetings: Meeting[];
  selectedId: number | null;
  selectedIds: number[];
  recordingMeetingId: number | null;
  onSelect: (id: number, mode: SelectMode) => void;
  onOpenMatch?: (id: number, match: SearchMatch) => void;
  onExport: (ids: number[]) => void;
  onDelete: (id: number, title: string) => void;
  onCreate: () => void;
  creating: boolean;
  listEnd?: ReactNode;
  footer?: ReactNode;
  search?: ReactNode;
  searchResult?: SearchResult;
  emptyHint?: string;
}

const timeFormat: Intl.DateTimeFormatOptions = { hour: "numeric", minute: "2-digit" };

export function MeetingList({
  meetings,
  selectedId,
  selectedIds,
  recordingMeetingId,
  onSelect,
  onOpenMatch,
  onExport,
  onDelete,
  onCreate,
  creating,
  listEnd,
  footer,
  search,
  searchResult = NO_SEARCH,
  emptyHint = "Your meetings appear here.",
}: MeetingListProps) {
  const multiSelect = selectedIds.length > 1;
  const today = useToday();
  const groups = groupByDay(meetings, today);
  const [menu, setMenu] = useState<{ meetingId: number; x: number; y: number; opener: HTMLElement } | null>(null);
  const closeMenu = useCallback(
    (restoreFocus: boolean) => {
      if (restoreFocus) menu?.opener.focus();
      setMenu(null);
    },
    [menu],
  );

  function openMenu(meetingId: number, event: MouseEvent<HTMLElement> | { currentTarget: HTMLElement }) {
    const opener = event.currentTarget;
    const atPointer = "clientX" in event && (event.clientX !== 0 || event.clientY !== 0);
    const box = opener.getBoundingClientRect();
    setMenu({
      meetingId,
      x: atPointer ? event.clientX : box.left + 8,
      y: atPointer ? event.clientY : box.bottom,
      opener,
    });
  }

  function rowActions(meetingId: number): RowActions {
    return {
      onClick: (event) => onSelect(meetingId, selectMode(event)),
      onContextMenu: (event) => {
        event.preventDefault();
        openMenu(meetingId, event);
      },
      onKeyDown: (event) => {
        if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
          event.preventDefault();
          openMenu(meetingId, event);
        }
      },
    };
  }

  function menuFor(meetingId: number): { label: string; items: MenuItem[] } {
    const title = meetings.find((m) => m.id === meetingId)?.title ?? "Meeting";
    if (multiSelect && selectedIds.includes(meetingId)) {
      return {
        label: `${selectedIds.length} selected meetings`,
        items: [{ label: `Export ${selectedIds.length} meetings`, onSelect: () => onExport(selectedIds) }],
      };
    }
    return {
      label: title,
      items: [
        { label: "Export", onSelect: () => onExport([meetingId]) },
        { label: "Delete", onSelect: () => onDelete(meetingId, title), danger: true },
      ],
    };
  }

  return (
    <nav className="sidebar" aria-label="Meetings">
      <div className="sidebar-top">
        <button type="button" className="button primary full-width" onClick={onCreate} disabled={creating}>
          {creating ? "Creating…" : "New meeting"}
        </button>
        {search}
      </div>

      <div className="sidebar-list">
      {groups.length === 0 ? (
        <p className="empty-hint sidebar-hint">{emptyHint}</p>
      ) : (
        groups.map((group) => (
          <section key={group.label} className="day-group" aria-label={group.label}>
            <h2 className="pane-heading">{group.label}</h2>
            <ul className="meeting-list">
              {group.meetings.map((meeting) => {
                const meta =
                  meeting.id === recordingMeetingId
                    ? "Recording"
                    : new Date(meeting.createdAt).toLocaleTimeString(undefined, timeFormat);
                const titleId = `meeting-title-${meeting.id}`;
                const matches = searchResult.matches.get(meeting.id);
                const inSelection = multiSelect && selectedIds.includes(meeting.id);
                return (
                  <li key={meeting.id}>
                    <button
                      type="button"
                      className={`meeting-item ${inSelection ? "is-selected" : ""}`}
                      aria-label={`${meeting.title}, ${meta}${inSelection ? ", selected" : ""}`}
                      aria-current={meeting.id === selectedId ? "page" : undefined}
                      {...rowActions(meeting.id)}
                    >
                      <span id={titleId} className="meeting-title">{meeting.title}</span>
                      <span className="meeting-meta">{meta}</span>
                    </button>
                    {matches && (
                      <SearchMatches
                        key={searchResult.query}
                        titleId={titleId}
                        query={searchResult.query}
                        matches={matches}
                        actions={rowActions(meeting.id)}
                        onOpen={(match) => onOpenMatch?.(meeting.id, match)}
                      />
                    )}
                  </li>
                );
              })}
            </ul>
          </section>
        ))
      )}
      {listEnd}
      </div>
      {footer && <div className="sidebar-bottom">{footer}</div>}
      {menu && <ContextMenu {...menuFor(menu.meetingId)} x={menu.x} y={menu.y} onClose={closeMenu} />}
    </nav>
  );
}
