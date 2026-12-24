import type { ComponentProps, MouseEvent } from "react";
import type { MeetingMatches, SearchMatch } from "../../lib/api";
import { selectMode } from "./selection";

export type RowActions = Required<Pick<ComponentProps<"button">, "onClick" | "onContextMenu" | "onKeyDown">>;

const placeLabel: Record<SearchMatch["place"], string> = {
  notes: "My notes",
  summary: "Summary",
  transcript: "Transcript",
};

interface SearchMatchesProps {
  matches: MeetingMatches;
  actions: RowActions;
  onOpen: (match: SearchMatch) => void;
}

export function SearchMatches({ matches, actions, onOpen }: SearchMatchesProps) {
  return <MatchButton match={matches.best} actions={actions} onOpen={onOpen} />;
}

interface MatchButtonProps {
  match: SearchMatch;
  actions: RowActions;
  onOpen: (match: SearchMatch) => void;
}

function MatchButton({ match, actions, onOpen }: MatchButtonProps) {
  function open(event: MouseEvent<HTMLButtonElement>) {
    if (selectMode(event) !== "single") return actions.onClick(event);
    event.currentTarget.focus();
    onOpen(match);
  }

  return (
    <button type="button" className="match-item" {...actions} onClick={open}>
      <span className="match-place">{placeLabel[match.place]}:</span>{" "}
      {match.excerpt.map((piece, index) => (piece.matched ? <mark key={index}>{piece.text}</mark> : piece.text))}
    </button>
  );
}
