import type { Source } from "../../lib/api";

export const BAR_COUNT = 5;
export const MIN_HEIGHT = 0.12;
const QUIETEST_DB = -50;
const LOUDEST_DB = -10;
const LOUDNESS_CURVE = 2;

export function barHeight(rms: number): number {
  if (!(rms > 0)) return MIN_HEIGHT;
  const decibels = 20 * Math.log10(rms);
  const loudness = Math.min(1, Math.max(0, (decibels - QUIETEST_DB) / (LOUDEST_DB - QUIETEST_DB)));
  return MIN_HEIGHT + (1 - MIN_HEIGHT) * loudness ** LOUDNESS_CURVE;
}

export type Wave = { bars: number[]; waiting: Partial<Record<Source, number>> };

export function silentWave(): Wave {
  return { bars: new Array<number>(BAR_COUNT).fill(0), waiting: {} };
}

export function addLevel(wave: Wave, source: Source, rms: number): Wave {
  if (wave.waiting[source] === undefined) {
    return { bars: wave.bars, waiting: { ...wave.waiting, [source]: rms } };
  }
  return { bars: [...wave.bars.slice(1), loudest(wave.waiting)], waiting: { [source]: rms } };
}

function loudest(levels: Wave["waiting"]): number {
  return Math.max(...Object.values(levels));
}
