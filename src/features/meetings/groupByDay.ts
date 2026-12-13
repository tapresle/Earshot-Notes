import type { Meeting } from "../../lib/api";

export interface DayGroup {
  label: string;
  meetings: Meeting[];
}

export function startOfDay(ms: number): number {
  const date = new Date(ms);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

function dayLabel(dayStart: number, now: number, locale?: string): string {
  const today = startOfDay(now);
  if (dayStart === today) return "Today";
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  if (dayStart === yesterday.getTime()) return "Yesterday";

  const sameYear = new Date(dayStart).getFullYear() === new Date(now).getFullYear();
  return new Date(dayStart).toLocaleDateString(locale, {
    weekday: "short",
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}

export function groupByDay(meetings: Meeting[], now: number, locale?: string): DayGroup[] {
  const groups: DayGroup[] = [];
  let currentDay: number | null = null;
  let current: DayGroup | undefined;
  for (const meeting of meetings) {
    const day = startOfDay(meeting.createdAt);
    if (current === undefined || day !== currentDay) {
      current = { label: dayLabel(day, now, locale), meetings: [] };
      groups.push(current);
      currentDay = day;
    }
    current.meetings.push(meeting);
  }
  return groups;
}
