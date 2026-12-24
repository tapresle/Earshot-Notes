import type { ComponentProps } from "react";
import type { MeetingMatches, SearchMatch } from "../../lib/api";

export type RowActions = Required<Pick<ComponentProps<"button">, "onClick" | "onContextMenu" | "onKeyDown">>;

const placeLabel: Record<SearchMatch["place"], string> = {
  notes: "My notes",
  summary: "Summary",
  transcript: "Transcript",
};

interface SearchMatchesProps {
  matches: MeetingMatches;
  actions: RowActions;
}

export function SearchMatches({ matches, actions }: SearchMatchesProps) {
  return <MatchButton match={matches.best} actions={actions} />;
}

function MatchButton({ match, actions }: { match: SearchMatch; actions: RowActions }) {
  return (
    <button type="button" className="match-item" {...actions}>
      <span className="match-place">{placeLabel[match.place]}:</span>{" "}
      {match.excerpt.map((piece, index) => (piece.matched ? <mark key={index}>{piece.text}</mark> : piece.text))}
    </button>
  );
}
