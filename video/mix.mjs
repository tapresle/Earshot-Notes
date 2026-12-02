import { spawnSync } from "node:child_process";
import { DURATION } from "./timing.mjs";

const T0 = 0.438;

const STRETCH = 0.96;
const bar = (k) => 0.575 + k * 2.4;
const SEGMENTS = [
  [bar(38), bar(48)],
  [bar(21), bar(40)],
  [bar(52), 134.65],
];
const CROSSFADE = 0.03;
const DUCK = { from: 15.4, to: 60.4, by: 0.15 };

const SOUNDS = {
  click: { gain: 5, loudest: 0.1 },
  chime: { gain: -4, loudest: 0 },
  type: { gain: 0, loudest: 0.1 },
};

export function mix({ cues, paths, out, gainDb = 0 }) {
  const inputs = ["-i", paths.music];
  const filters = [];
  SEGMENTS.forEach(([a, b], i) => {
    const lo = a - (i ? CROSSFADE / 2 : 0);
    const hi = b + (i < SEGMENTS.length - 1 ? CROSSFADE / 2 : 0);
    filters.push(`[0:a]atrim=${lo.toFixed(4)}:${hi.toFixed(4)},asetpts=N/SR/TB,atempo=${STRETCH}[seg${i}]`);
  });
  let joined = "[seg0]";
  for (let i = 1; i < SEGMENTS.length; i++) {
    filters.push(`${joined}[seg${i}]acrossfade=d=${CROSSFADE}:c1=tri:c2=tri[join${i}]`);
    joined = `[join${i}]`;
  }
  const duck = `1-${DUCK.by}*clip((t-${DUCK.from})/0.8,0,1)*clip((${DUCK.to}-t)/0.8,0,1)`;
  filters.push(
    `${joined}afade=t=in:d=0.05,adelay=${Math.round(T0 * 1000)}:all=1,` +
      `afade=t=out:st=${(DURATION - 2).toFixed(3)}:d=2,volume='${duck}':eval=frame,` +
      "aresample=48000,aformat=channel_layouts=stereo[music]",
  );

  const effects = cues.map((cue, i) => {
    const { gain, loudest } = SOUNDS[cue.name];
    const n = i + 1;
    inputs.push("-i", paths[cue.name]);
    let chain = `[${n}:a]aresample=48000,aformat=channel_layouts=stereo`;
    if (cue.name === "type") {
      const length = cue.t1 - cue.t;
      chain +=
        `,aloop=loop=-1:size=2e6,atrim=${loudest}:${(loudest + length).toFixed(3)},asetpts=N/SR/TB,` +
        `afade=t=out:st=${Math.max(0, length - 0.15).toFixed(3)}:d=0.15`;
    } else {
      chain += `,atrim=${loudest},asetpts=N/SR/TB`;
      if (cue.name === "click") chain += ",highpass=f=250,lowpass=f=5000";
    }
    filters.push(`${chain},volume=${gain}dB,adelay=${Math.round(cue.t * 1000)}:all=1[fx${n}]`);
    return `[fx${n}]`;
  });
  filters.push(`${effects.join("")}amix=inputs=${effects.length}:normalize=0[effects]`);
  filters.push("[music][effects]amix=inputs=2:normalize=0:duration=first[mix]");
  filters.push(`[mix]atrim=0:${DURATION},volume=${gainDb.toFixed(2)}dB[out]`);

  const codec = out.endsWith(".wav") ? ["-c:a", "pcm_f32le"] : ["-c:a", "aac", "-b:a", "256k"];
  ffmpeg([...inputs, "-filter_complex", filters.join(";"), "-map", "[out]", "-ar", "48000", ...codec, out]);
}

export function loudness(file) {
  const result = spawnSync("ffmpeg", ["-hide_banner", "-i", file, "-af", "ebur128=peak=true", "-f", "null", "-"], {
    encoding: "utf8",
  });
  const summary = result.stderr.slice(result.stderr.lastIndexOf("Summary:"));
  const integrated = Number(summary.match(/I:\s+(-?[\d.]+) LUFS/)?.[1]);
  const peak = Number(summary.match(/Peak:\s+(-?[\d.]+) dBFS/)?.[1]);
  if (Number.isNaN(integrated)) throw new Error(`Couldn't measure the loudness of ${file}.`);
  return { integrated, peak };
}

export function ffmpeg(args) {
  const result = spawnSync("ffmpeg", ["-y", "-v", "error", ...args], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(`ffmpeg failed:\n${result.stderr}`);
}
