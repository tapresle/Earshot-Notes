import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type PointerEvent } from "react";
import { api, type Source } from "../../lib/api";
import { addLevel, BAR_COUNT, barHeight } from "./levels";

const DRAG_DISTANCE = 3;
export const SILENT_AFTER_MS = 300;

type Levels = Record<Source, number[]>;

function silence(): number[] {
  return new Array<number>(BAR_COUNT).fill(0);
}

export function Overlay() {
  const [levels, setLevels] = useState<Levels>({ me: silence(), them: silence() });
  const press = useRef<{ x: number; y: number } | null>(null);
  const dragged = useRef(false);

  useEffect(() => {
    const silencers = new Map<Source, ReturnType<typeof setTimeout>>();
    const unlisten = api.onRecordingLevel(({ source, rms }) => {
      setLevels((current) => ({ ...current, [source]: addLevel(current[source], rms) }));
      clearTimeout(silencers.get(source));
      silencers.set(
        source,
        setTimeout(() => setLevels((current) => ({ ...current, [source]: silence() })), SILENT_AFTER_MS),
      );
    });
    return () => {
      silencers.forEach(clearTimeout);
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);

  function startPress(event: PointerEvent) {
    dragged.current = false;
    press.current = event.button === 0 ? { x: event.clientX, y: event.clientY } : null;
  }

  function dragIfMoved(event: PointerEvent) {
    const start = press.current;
    if (!start) return;
    if (Math.hypot(event.clientX - start.x, event.clientY - start.y) < DRAG_DISTANCE) return;
    press.current = null;
    dragged.current = true;
    getCurrentWindow()
      .startDragging()
      .catch((error: unknown) => console.error("couldn't move the recording overlay", error));
  }

  function openUnlessDragged() {
    press.current = null;
    if (dragged.current) return;
    api.showMainWindow().catch((error: unknown) => console.error("couldn't open Earshot Notes", error));
  }

  return (
    <button
      type="button"
      className="overlay"
      aria-label="Recording. Open Earshot Notes"
      onPointerDown={startPress}
      onPointerMove={dragIfMoved}
      onClick={openUnlessDragged}
    >
      <Waveform source="me" levels={levels.me} />
      <Waveform source="them" levels={levels.them} />
    </button>
  );
}

function Waveform({ source, levels }: { source: Source; levels: number[] }) {
  return (
    <span className="overlay-wave" data-source={source} aria-hidden="true">
      {levels.map((rms, index) => (
        <span key={index} className="overlay-bar" style={{ height: `${barHeight(rms) * 100}%` }} />
      ))}
    </span>
  );
}
