import { type ComponentProps, type MouseEvent, useState } from "react";
import { api, errorMessage, MAX_LISTED_MATCHES, type MeetingMatches, type SearchMatch } from "../../lib/api";
import { selectMode } from "./selection";

export type RowActions = Required<Pick<ComponentProps<"button">, "onClick" | "onContextMenu" | "onKeyDown">>;

const placeLabel: Record<SearchMatch["place"], string> = {
  notes: "My notes",
  summary: "Summary",
  transcript: "Transcript",
};

interface SearchMatchesProps {
  titleId: string;
  query: string;
  matches: MeetingMatches;
  actions: RowActions;
  onOpen: (match: SearchMatch) => void;
}

type OtherMatches =
  | { kind: "closed" }
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | { kind: "open"; matches: SearchMatch[] };

export function SearchMatches({ titleId, query, matches, actions, onOpen }: SearchMatchesProps) {
  const { meetingId, total, best } = matches;
  const [others, setOthers] = useState<OtherMatches>({ kind: "closed" });
  const open = others.kind === "open";
  const shown = open ? others.matches : [best];

  async function openOthers() {
    if (others.kind === "loading") return;
    setOthers({ kind: "loading" });
    try {
      setOthers({ kind: "open", matches: await api.meetingMatches(meetingId, query) });
    } catch (error) {
      setOthers({ kind: "error", message: errorMessage(error) });
    }
  }

  return (
    <>
      {shown.map((match, index) => (
        <MatchButton key={index} titleId={titleId} match={match} actions={actions} onOpen={onOpen} />
      ))}
      {open && shown.length === 0 && <p className="match-hint">These matches are no longer in the meeting.</p>}
      {shown.length === MAX_LISTED_MATCHES && total > MAX_LISTED_MATCHES && (
        <p className="match-hint">
          These are the first {MAX_LISTED_MATCHES} of {total} matches. Add a word to find fewer.
        </p>
      )}
      {others.kind === "error" && (
        <p className="field-error match-hint" role="alert">
          Couldn't load the matches. {others.message}
        </p>
      )}
      {total > 1 && (
        <button
          type="button"
          className="match-toggle"
          aria-describedby={titleId}
          aria-expanded={open}
          aria-busy={others.kind === "loading"}
          onClick={() => (open ? setOthers({ kind: "closed" }) : void openOthers())}
        >
          {open ? "Show fewer matches" : `${total - 1} more ${total === 2 ? "match" : "matches"}`}
        </button>
      )}
    </>
  );
}

interface MatchButtonProps {
  titleId: string;
  match: SearchMatch;
  actions: RowActions;
  onOpen: (match: SearchMatch) => void;
}

function MatchButton({ titleId, match, actions, onOpen }: MatchButtonProps) {
  function open(event: MouseEvent<HTMLButtonElement>) {
    if (selectMode(event) !== "single") return actions.onClick(event);
    event.currentTarget.focus();
    onOpen(match);
  }

  return (
    <button type="button" className="match-item" aria-describedby={titleId} {...actions} onClick={open}>
      <span className="match-place">{placeLabel[match.place]}:</span>{" "}
      {match.excerpt.map((piece, index) => (piece.matched ? <mark key={index}>{piece.text}</mark> : piece.text))}
    </button>
  );
}
