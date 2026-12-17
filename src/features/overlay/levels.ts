export const BAR_COUNT = 5;
export const MIN_HEIGHT = 0.12;
const QUIETEST_DB = -60;
const LOUDEST_DB = -10;

export function barHeight(rms: number): number {
  if (!(rms > 0)) return MIN_HEIGHT;
  const decibels = 20 * Math.log10(rms);
  const loudness = (decibels - QUIETEST_DB) / (LOUDEST_DB - QUIETEST_DB);
  return MIN_HEIGHT + (1 - MIN_HEIGHT) * Math.min(1, Math.max(0, loudness));
}

export function addLevel(history: number[], rms: number): number[] {
  return [...history.slice(1), rms];
}
