import type { Mark } from "../../lib/api";

export function isMarked(marks: Mark[], startMs: number, endMs: number): boolean {
  return marks.some((mark) => startMs <= mark.toMs && endMs > mark.fromMs);
}
