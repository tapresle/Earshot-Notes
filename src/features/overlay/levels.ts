import type { Source } from "../../lib/api";

export const BAR_COUNT = 5;
export const MIN_HEIGHT = 0.12;
export const SCALE_TOP = 0.9;
export const MAX_LOW = 0.8;
const MAX_HIGH = 1;
const QUIETEST_DB = -50;
const LOUDEST_DB = -10;
const LOUDNESS_CURVE = 2;

export type Random = () => number;

export function barHeight(rms: number, random: Random): number {
  if (!(rms > 0)) return MIN_HEIGHT;
  const loudness = (20 * Math.log10(rms) - QUIETEST_DB) / (LOUDEST_DB - QUIETEST_DB);
  if (loudness >= 1) return MAX_LOW + (MAX_HIGH - MAX_LOW) * random();
  return MIN_HEIGHT + (SCALE_TOP - MIN_HEIGHT) * Math.max(0, loudness) ** LOUDNESS_CURVE;
}

export type Wave = { bars: number[]; waiting: Partial<Record<Source, number>> };

export function silentWave(): Wave {
  return { bars: new Array<number>(BAR_COUNT).fill(MIN_HEIGHT), waiting: {} };
}

export function addLevel(wave: Wave, source: Source, rms: number, random: Random): Wave {
  if (wave.waiting[source] === undefined) {
    return { bars: wave.bars, waiting: { ...wave.waiting, [source]: rms } };
  }
  const height = barHeight(loudest(wave.waiting), random);
  return { bars: [...wave.bars.slice(1), height], waiting: { [source]: rms } };
}

function loudest(levels: Wave["waiting"]): number {
  return Math.max(...Object.values(levels));
}
