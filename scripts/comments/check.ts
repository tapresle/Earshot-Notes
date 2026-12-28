import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

export interface Comment {
  file: string;
  line: number;
  text: string;
}

export type Counts = Record<string, number>;

interface Span {
  start: number;
  end: number;
}

const SLASH_LANGUAGES = new Set(["rs", "ts", "tsx", "js", "mjs", "cjs", "swift", "c", "h", "m", "css"]);
const HASH_LANGUAGES = new Set(["sh", "toml", "yml", "yaml"]);
const OTHER_LANGUAGES = new Set(["html", "plist", "sql", "gitignore"]);
const SCRIPT_LANGUAGES = new Set(["ts", "tsx", "js", "mjs", "cjs"]);
const IGNORED_PATHS = /^(docs\/|site\/images\/|src-tauri\/resources\/|src-tauri\/vendor\/|node_modules\/|dist\/)/;
const NATIVE_CONTRACT_HEADERS = new Set([
  "src-tauri/crates/macos-audio/native/accessibility.h",
  "src-tauri/crates/macos-audio/native/audio_tap.h",
  "src-tauri/crates/macos-audio/native/keychain.h",
  "src-tauri/crates/whisper-sys/native/earshot_whisper.h",
]);
const SHIPPED_MIGRATIONS_WITH_COMMENTS = new Set([
  "src-tauri/migrations/0001_meetings_and_notes.sql",
  "src-tauri/migrations/0002_transcript_segments.sql",
  "src-tauri/migrations/0003_summaries_and_models.sql",
  "src-tauri/migrations/0004_meetings_page_index.sql",
  "src-tauri/migrations/0005_meeting_search.sql",
  "src-tauri/migrations/0006_transcript_heard_text.sql",
  "src-tauri/migrations/0007_chat.sql",
]);
const TOOL_DIRECTIVE = /^(\/\/ @vitest-environment \w+|\/\/\/ <reference types="[^"]+" \/>)$/;
const PINNED_ACTION_VERSION = /uses: [\w./-]+@[0-9a-f]{40} # v\d+(\.\d+)*$/;
const RUST_RAW_STRING = /^r(#*)"/;
const RUST_CHAR = /^'(\\u\{[0-9a-fA-F]+\}|\\.|[^\\'\n])'/;
const REGEX_LITERAL = /^\/(\\.|\[(\\.|[^\]])*\]|[^/\\\n])+\/[a-z]*/;
const SQL_STRING_NAME_OR_COMMENT = /'(?:[^']|'')*'|"(?:[^"]|"")*"|--[^\n]*|\/\*[\s\S]*?(?:\*\/|$)/g;
const BEFORE_REGEX = /(^|[(,=:[!&|?{};]|\breturn)\s*$/;

export const BASELINE_PATH = "scripts/comments/baseline.json";

export function extension(path: string): string {
  return path.slice(path.lastIndexOf(".") + 1);
}

export function isChecked(path: string): boolean {
  const ext = extension(path);
  return (
    !IGNORED_PATHS.test(path) &&
    (SLASH_LANGUAGES.has(ext) || HASH_LANGUAGES.has(ext) || OTHER_LANGUAGES.has(ext))
  );
}

function stringEnd(source: string, start: number, quote: string, multiline: boolean): number {
  let index = start + 1;
  while (index < source.length && source[index] !== quote) {
    if (source[index] === "\\") index += 1;
    else if (source[index] === "\n" && !multiline) return index;
    index += 1;
  }
  return index + 1;
}

function slashComments(source: string, ext: string): Span[] {
  const spans: Span[] = [];
  const lineComments = ext !== "css";
  let index = 0;
  while (index < source.length) {
    const char = source[index];
    const rest = source.slice(index, index + 2);
    const previous = source[index - 1] ?? "";
    if (ext === "rs" && char === "r" && !/[\w]/.test(previous) && RUST_RAW_STRING.test(source.slice(index, index + 260))) {
      const hashes = RUST_RAW_STRING.exec(source.slice(index))![1];
      const close = source.indexOf(`"${hashes}`, index + hashes.length + 2);
      index = close < 0 ? source.length : close + 1 + hashes.length;
    } else if (ext === "rs" && char === "'") {
      const literal = RUST_CHAR.exec(source.slice(index, index + 12));
      index += literal ? literal[0].length : 1;
    } else if (char === '"' || ((char === "'" || char === "`") && ext !== "rs" && ext !== "css")) {
      index = stringEnd(source, index, char, char === "`" || ext === "rs");
    } else if (rest === "//" && lineComments) {
      const newline = source.indexOf("\n", index);
      const end = newline < 0 ? source.length : newline;
      spans.push({ start: index, end });
      index = end;
    } else if (rest === "/*") {
      const close = source.indexOf("*/", index + 2);
      const end = close < 0 ? source.length : close + 2;
      spans.push({ start: index, end });
      index = end;
    } else if (SCRIPT_LANGUAGES.has(ext) && char === "/" && BEFORE_REGEX.test(source.slice(Math.max(0, index - 20), index))) {
      const literal = REGEX_LITERAL.exec(source.slice(index));
      index += literal ? literal[0].length : 1;
    } else {
      index += 1;
    }
  }
  return spans;
}

function hashComments(source: string): Span[] {
  const spans: Span[] = [];
  let lineStart = 0;
  for (const line of source.split("\n")) {
    let quote: string | null = null;
    for (let column = 0; column < line.length; column += 1) {
      const char = line[column];
      if (quote) {
        if (char === "\\" && quote === '"') column += 1;
        else if (char === quote) quote = null;
      } else if (char === '"' || char === "'") {
        quote = char;
      } else if (char === "#" && (column === 0 || /[ \t]/.test(line[column - 1]))) {
        const shebang = lineStart === 0 && line.startsWith("#!");
        if (!shebang) {
          spans.push({ start: lineStart + column, end: lineStart + line.length });
        }
        break;
      }
    }
    lineStart += line.length + 1;
  }
  return spans;
}

function spanOf(match: RegExpExecArray): Span {
  return { start: match.index, end: match.index + match[0].length };
}

function sqlComments(source: string): Span[] {
  return [...source.matchAll(SQL_STRING_NAME_OR_COMMENT)]
    .filter(([text]) => text.startsWith("--") || text.startsWith("/*"))
    .map(spanOf);
}

function ignoreFileComments(source: string): Span[] {
  return [...source.matchAll(/^#.*/gm)].map(spanOf);
}

function xmlComments(source: string): Span[] {
  return [...source.matchAll(/<!--[\s\S]*?-->/g)].map(spanOf);
}

function htmlComments(source: string): Span[] {
  const spans = xmlComments(source);
  for (const match of source.matchAll(/<(script|style)[^>]*>([\s\S]*?)<\/\1>/g)) {
    const body = match[2];
    const offset = match.index + match[0].indexOf(body);
    for (const span of slashComments(body, match[1] === "script" ? "js" : "css")) {
      spans.push({ start: offset + span.start, end: offset + span.end });
    }
  }
  return spans.sort((a, b) => a.start - b.start);
}

function commentSpans(source: string, ext: string): Span[] {
  if (ext === "html") return htmlComments(source);
  if (ext === "plist") return xmlComments(source);
  if (ext === "sql") return sqlComments(source);
  if (ext === "gitignore") return ignoreFileComments(source);
  if (HASH_LANGUAGES.has(ext)) return hashComments(source);
  return slashComments(source, ext);
}

export function findComments(file: string, source: string): Comment[] {
  return commentSpans(source, extension(file)).map(({ start, end }) => ({
    file,
    line: source.slice(0, start).split("\n").length,
    text: source.slice(start, end),
  }));
}

function isSafetyComment(lines: string[], line: number): boolean {
  let index = line - 1;
  while (index > 0 && lines[index].trim().startsWith("//") && !lines[index].trim().startsWith("// SAFETY:")) {
    index -= 1;
  }
  return lines[index].trim().startsWith("// SAFETY:");
}

export function isExempt(comment: Comment, source: string): boolean {
  if (NATIVE_CONTRACT_HEADERS.has(comment.file)) return true;
  if (SHIPPED_MIGRATIONS_WITH_COMMENTS.has(comment.file)) return true;
  if (TOOL_DIRECTIVE.test(comment.text)) return true;
  const lines = source.split("\n");
  if (extension(comment.file) === "rs" && isSafetyComment(lines, comment.line)) return true;
  return HASH_LANGUAGES.has(extension(comment.file)) && PINNED_ACTION_VERSION.test(lines[comment.line - 1]);
}

export function countedComments(file: string, source: string): Comment[] {
  return findComments(file, source).filter((comment) => !isExempt(comment, source));
}

export function compare(counts: Counts, baseline: Counts): string[] {
  const files = [...new Set([...Object.keys(counts), ...Object.keys(baseline)])].sort();
  const problems: string[] = [];
  for (const file of files) {
    const count = counts[file] ?? 0;
    const allowed = baseline[file] ?? 0;
    if (count > allowed) {
      problems.push(`${file}: ${count} comments, but the baseline allows ${allowed}. Remove the new comments.`);
    } else if (count < allowed) {
      problems.push(
        `${file}: ${count} comments, fewer than the baseline's ${allowed}. Run \`node scripts/comments/check.ts --update\` to lower the baseline.`,
      );
    }
  }
  return problems;
}

export function tighten(counts: Counts, baseline: Counts): Counts {
  const tightened: Counts = {};
  for (const file of Object.keys(baseline).sort()) {
    const count = Math.min(counts[file] ?? 0, baseline[file]);
    if (count > 0) tightened[file] = count;
  }
  return tightened;
}

function git(args: string[]): string {
  return execFileSync("git", args, { encoding: "utf8" });
}

export function trackedFiles(): string[] {
  return git(["ls-files"]).split("\n").filter(isChecked);
}

export function changedFiles(base: string): string[] {
  const mergeBase = git(["merge-base", "HEAD", base]).trim();
  const committed = git(["diff", "--name-only", "--diff-filter=d", mergeBase]).split("\n");
  const untracked = git(["ls-files", "--others", "--exclude-standard"]).split("\n");
  return [...new Set([...committed, ...untracked])].filter(isChecked).sort();
}

function readComments(files: string[]): Comment[] {
  return files.flatMap((file) => countedComments(file, readFileSync(file, "utf8")));
}

export function countByFile(comments: Comment[]): Counts {
  const counts: Counts = {};
  for (const comment of comments) counts[comment.file] = (counts[comment.file] ?? 0) + 1;
  return counts;
}

function readBaseline(): Counts {
  return JSON.parse(readFileSync(BASELINE_PATH, "utf8")) as Counts;
}

function writeBaseline(baseline: Counts): void {
  writeFileSync(BASELINE_PATH, `${JSON.stringify(baseline, null, 2)}\n`);
}

function main(args: string[]): number {
  if (args[0] === "--list") {
    const scope = args[1] === "--changed" ? changedFiles(args[2] ?? "main") : args.length > 1 ? args.slice(1).filter(isChecked) : trackedFiles();
    for (const comment of readComments(scope)) {
      console.log(`${comment.file}:${comment.line}: ${comment.text.replaceAll("\n", "\n    ")}`);
    }
    return 0;
  }
  const counts = countByFile(readComments(trackedFiles()));
  const baseline = readBaseline();
  if (args[0] === "--update") {
    const raised = compare(counts, baseline).filter((problem) => problem.includes("Remove the new comments"));
    if (raised.length > 0) {
      console.error(raised.join("\n"));
      return 1;
    }
    writeBaseline(tighten(counts, baseline));
    return 0;
  }
  const problems = compare(counts, baseline);
  if (problems.length > 0) {
    console.error(`Code has no comments (docs/decisions/process/no-code-comments.md).\n${problems.join("\n")}`);
    return 1;
  }
  return 0;
}

if (import.meta.main) {
  process.exitCode = main(process.argv.slice(2));
}
