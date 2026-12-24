import type { ExcerptPiece, MeetingDetail, SearchMatch, Summary, TranscriptSegment } from "../lib/api";

export interface Searchable {
  meeting: MeetingDetail;
  summary: Summary | undefined;
  segments: TranscriptSegment[];
}

const WORD = /[\p{L}\p{N}]+/gu;

export function searchTerms(query: string): string[] {
  return query.toLowerCase().match(WORD) ?? [];
}

function startsWithTerm(word: string, terms: string[]): boolean {
  return terms.some((term) => word.toLowerCase().startsWith(term));
}

export function containsEveryTerm({ meeting, summary, segments }: Searchable, terms: string[]): boolean {
  const text = [meeting.title, meeting.notesMarkdown, summary?.bodyMarkdown ?? "", ...segments.map((s) => s.text)];
  const words = searchTerms(text.join(" "));
  return terms.every((term) => words.some((word) => word.startsWith(term)));
}

function marked(text: string, terms: string[]): ExcerptPiece[] {
  return text
    .split(/([\p{L}\p{N}]+)/u)
    .filter(Boolean)
    .map((piece) => ({ text: piece, matched: startsWithTerm(piece, terms) }));
}

function termsIn(text: string, terms: string[]): number {
  return terms.filter((term) => searchTerms(text).some((word) => word.startsWith(term))).length;
}

function withoutMarkup(line: string): string {
  return line.replace(/^[\s#>*+-]+/, "").replace(/\*\*|`/g, "");
}

const linesOf = (markdown: string) => [...new Set(markdown.split("\n"))];

export function searchMatches({ meeting, summary, segments }: Searchable, terms: string[]): SearchMatch[] {
  const lines: { text: string; match: SearchMatch }[] = [
    ...linesOf(meeting.notesMarkdown).map((passage) => ({
      text: passage,
      match: {
        place: "notes" as const,
        excerpt: marked(withoutMarkup(passage), terms),
        passage,
        segmentId: null,
        startMs: null,
      },
    })),
    ...linesOf(summary?.bodyMarkdown ?? "").map((line) => ({
      text: line,
      match: {
        place: "summary" as const,
        excerpt: marked(withoutMarkup(line), terms),
        passage: null,
        segmentId: null,
        startMs: null,
      },
    })),
    ...[...segments]
      .sort((a, b) => a.startMs - b.startMs || a.id - b.id)
      .map(({ id, startMs, text }) => ({
        text,
        match: {
          place: "transcript" as const,
          excerpt: marked(text, terms),
          passage: null,
          segmentId: id,
          startMs,
        },
      })),
  ];
  return lines
    .filter(({ text }) => termsIn(text, terms) > 0)
    .sort((a, b) => termsIn(b.text, terms) - termsIn(a.text, terms))
    .map(({ match }) => match);
}
