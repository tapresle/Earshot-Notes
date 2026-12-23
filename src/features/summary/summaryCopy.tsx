import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { api, type Meeting, type Summary } from "../../lib/api";
import { Markdown } from "./Markdown";
import { partialSummaryLine } from "./partialSummary";

const DEFAULT_TITLE = "Untitled meeting";

export async function copySummary(summary: Summary): Promise<void> {
  const markdown = api.getMeeting(summary.meetingId).then((meeting) => summaryMarkdown(meeting, summary));
  const item = new ClipboardItem({
    "text/html": markdown.then((source) => new Blob([summaryHtml(source)], { type: "text/html" })),
    "text/plain": markdown.then((source) => new Blob([source], { type: "text/plain" })),
  });
  await navigator.clipboard.write([item]);
}

export function summaryMarkdown(meeting: Meeting, summary: Summary, locale?: string): string {
  const paragraphs = [`# ${heading(meeting, locale)}`];
  if (!summary.isFinal) paragraphs.push(partialSummaryLine(summary.uptoMs));
  paragraphs.push(summary.bodyMarkdown.trim());
  return paragraphs.join("\n\n");
}

function heading(meeting: Meeting, locale?: string): string {
  const date = new Date(meeting.startedAt ?? meeting.createdAt).toLocaleDateString(locale, { dateStyle: "long" });
  return meeting.title === DEFAULT_TITLE ? date : `${escapeMarkdown(meeting.title)}, ${date}`;
}

function escapeMarkdown(text: string): string {
  return text.replace(/[\\*`]/g, "\\$&");
}

export function summaryHtml(markdown: string): string {
  const container = document.createElement("div");
  const root = createRoot(container);
  flushSync(() => root.render(<Markdown source={markdown} />));
  const html = container.innerHTML;
  root.unmount();
  return html;
}
