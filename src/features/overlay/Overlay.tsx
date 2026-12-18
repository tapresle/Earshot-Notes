import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type PointerEvent } from "react";
import { api } from "../../lib/api";
import { addLevel, silentWave, type Random } from "./levels";

const DRAG_DISTANCE = 3;
export const SILENT_AFTER_MS = 600;

export function Overlay({ random = Math.random }: { random?: Random }) {
  const [wave, setWave] = useState(silentWave);
  const press = useRef<{ x: number; y: number } | null>(null);
  const dragged = useRef(false);
  const randomNow = useRef(random);

  useEffect(() => {
    randomNow.current = random;
  }, [random]);

  useEffect(() => {
    let silencer: ReturnType<typeof setTimeout> | undefined;
    const unlisten = api.onRecordingLevel(({ source, rms }) => {
      setWave((current) => addLevel(current, source, rms, randomNow.current));
      clearTimeout(silencer);
      silencer = setTimeout(() => setWave(silentWave()), SILENT_AFTER_MS);
    });
    return () => {
      clearTimeout(silencer);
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
      <Waveform bars={wave.bars} />
    </button>
  );
}

function Waveform({ bars }: { bars: number[] }) {
  return (
    <span className="overlay-wave" aria-hidden="true">
      {bars.map((height, index) => (
        <span key={index} className="overlay-bar" style={{ height: `${height * 100}%` }} />
      ))}
    </span>
  );
}
