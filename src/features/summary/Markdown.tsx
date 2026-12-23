import { Fragment, type ReactNode } from "react";
import { trimWhiteSpace } from "../../lib/text";

export type RenderCitation = (labels: string[]) => ReactNode;

export function Markdown({ source, citation }: { source: string; citation?: RenderCitation }) {
  return <div className="markdown">{renderBlocks(source, citation)}</div>;
}

type Block =
  | { kind: "heading"; level: number; text: string }
  | { kind: "list"; ordered: boolean; start: number | undefined; items: ListItem[] }
  | { kind: "paragraph"; text: string };

interface ListItem {
  text: string;
  children: Block[];
}

const listMarker = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/;

function parse(lines: string[]): Block[] {
  const blocks: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lineAt(lines, i);
    if (!line.trim()) {
      i++;
      continue;
    }
    const heading = /^(#{1,6})\s+(.*)$/.exec(line.trim());
    if (heading) {
      const [, hashes = "", text = ""] = heading;
      blocks.push({ kind: "heading", level: hashes.length, text });
      i++;
      continue;
    }
    const marker = listMarker.exec(line);
    if (marker) {
      const [list, next] = parseList(lines, i, marker);
      blocks.push(list);
      i = next;
      continue;
    }
    const paragraph: string[] = [];
    while (i < lines.length && isParagraphLine(lineAt(lines, i))) {
      paragraph.push(lineAt(lines, i).trim());
      i++;
    }
    blocks.push({ kind: "paragraph", text: paragraph.join(" ") });
  }
  return blocks;
}

function lineAt(lines: string[], i: number): string {
  return lines[i] ?? "";
}

function isParagraphLine(line: string): boolean {
  return line.trim() !== "" && !listMarker.test(line) && !/^#{1,6}\s/.test(line.trim());
}

function parseList(lines: string[], from: number, first: RegExpExecArray): [Block, number] {
  const [, indent = "", bullet = ""] = first;
  const ordered = isNumber(bullet);
  const start = ordered ? startNumber(bullet) : undefined;
  const items: ListItem[] = [];
  let i = from;
  while (i < lines.length) {
    const line = lineAt(lines, i);
    const marker = listMarker.exec(line);
    if (!line.trim()) {
      i++;
      continue;
    }
    if (!marker) break;
    const [, markerIndent = "", markerBullet = "", text = ""] = marker;
    if (markerIndent.length < indent.length) break;
    const parent = items.at(-1);
    if (markerIndent.length > indent.length && parent) {
      const [child, next] = parseList(lines, i, marker);
      parent.children.push(child);
      i = next;
      continue;
    }
    if (isNumber(markerBullet) !== ordered) break;
    items.push({ text, children: [] });
    i++;
  }
  return [{ kind: "list", ordered, start, items }, i];
}

function isNumber(bullet: string): boolean {
  return /\d/.test(bullet);
}

function startNumber(bullet: string): number | undefined {
  const number = Number.parseInt(bullet, 10);
  return number === 1 ? undefined : number;
}

function renderBlocks(source: string, citation?: RenderCitation): ReactNode {
  return parse(source.split("\n")).map((block, key) => renderBlock(block, key, citation));
}

function renderBlock(block: Block, key: number, citation?: RenderCitation): ReactNode {
  switch (block.kind) {
    case "heading": {
      const level = Math.min(block.level + 1, 6);
      const Tag = `h${level}` as "h2";
      return <Tag key={key}>{inline(block.text, citation)}</Tag>;
    }
    case "paragraph":
      return <p key={key}>{inline(block.text, citation)}</p>;
    case "list": {
      const items = block.items.map((item, i) => (
        <li key={i}>
          {inline(item.text, citation)}
          {item.children.map((child, i) => renderBlock(child, i, citation))}
        </li>
      ));
      return block.ordered ? (
        <ol key={key} start={block.start}>
          {items}
        </ol>
      ) : (
        <ul key={key}>{items}</ul>
      );
    }
  }
}

const ESCAPABLE = /[!-/:-@[-`{-~]/;

const MAX_CITATION_BYTES = 80;

const CITATION_LABEL = /^[SN][0-9]+$/;

const utf8 = new TextEncoder();

function citationAt(rest: string): { labels: string[]; length: number } | null {
  if (rest[0] !== "[") return null;
  const end = rest.indexOf("]");
  if (end < 0) return null;
  const inside = rest.slice(1, end);
  if (inside.includes("[") || utf8.encode(inside).length > MAX_CITATION_BYTES) return null;
  const labels = inside.split(/[,;]/).map(trimWhiteSpace);
  return labels.every((label) => CITATION_LABEL.test(label)) ? { labels, length: end + 1 } : null;
}

function inline(text: string, citation?: RenderCitation): ReactNode {
  const nodes: ReactNode[] = [];
  let plain = "";
  const flush = () => {
    if (plain) nodes.push(<Fragment key={nodes.length}>{plain}</Fragment>);
    plain = "";
  };
  let i = 0;
  while (i < text.length) {
    const rest = text.slice(i);
    const escaped = rest[1];
    if (rest[0] === "\\" && escaped !== undefined && ESCAPABLE.test(escaped)) {
      plain += escaped;
      i += 2;
      continue;
    }
    const code = /^`([^`]+)`/.exec(rest);
    if (code) {
      flush();
      nodes.push(<code key={nodes.length}>{code[1]}</code>);
      i += code[0].length;
      continue;
    }
    const cited = citation && citationAt(rest);
    if (cited) {
      const rendered = citation(cited.labels);
      if (rendered == null) {
        plain = plain.trimEnd();
      } else {
        flush();
        nodes.push(<Fragment key={nodes.length}>{rendered}</Fragment>);
      }
      i += cited.length;
      continue;
    }
    const bold = /^\*\*((?:\\.|[^*\\])+)\*\*/.exec(rest);
    if (bold) {
      const [whole, inner = ""] = bold;
      flush();
      nodes.push(<strong key={nodes.length}>{inline(inner, citation)}</strong>);
      i += whole.length;
      continue;
    }
    plain += rest[0];
    i += 1;
  }
  flush();
  return nodes;
}
