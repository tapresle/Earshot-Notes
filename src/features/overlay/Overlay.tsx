import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type PointerEvent } from "react";
import { api } from "../../lib/api";
import { useMarkMoment, type MarkOutcome } from "../marks/useMarkMoment";
import { useRecordingMuted } from "../recording/useRecordingMuted";
import { addLevel, silentWave, type Random } from "./levels";

const DRAG_DISTANCE = 3;
export const SILENT_AFTER_MS = 600;

export function Overlay({ random = Math.random }: { random?: Random }) {
  const [wave, setWave] = useState(silentWave);
  const [hovered, setHovered] = useState(false);
  const muted = useRecordingMuted();
  const [muting, setMuting] = useState(false);
  const [stopping, setStopping] = useState(false);
  const { outcome, marking, mark } = useMarkMoment({ hideFailure: true });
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

  useEffect(() => {
    const unlisten = api.onOverlayHover((hover) => setHovered(hover.hovered));
    return () => {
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

  function wasClick() {
    press.current = null;
    return !dragged.current;
  }

  function openUnlessDragged() {
    if (!wasClick()) return;
    api.showMainWindow().catch((error: unknown) => console.error("couldn't open Earshot Notes", error));
  }

  function stopUnlessDragged() {
    if (!wasClick()) return;
    setStopping(true);
    api
      .stopRecordingFromOverlay()
      .catch((error: unknown) => console.error("couldn't stop the recording", error))
      .finally(() => setStopping(false));
  }

  function markUnlessDragged() {
    if (wasClick()) mark();
  }

  function toggleMuteUnlessDragged() {
    if (!wasClick()) return;
    setMuting(true);
    api
      .setRecordingMuted(!muted)
      .catch((error: unknown) => console.error("couldn't mute your microphone", error))
      .finally(() => setMuting(false));
  }

  return (
    <div className="overlay" onPointerDown={startPress} onPointerMove={dragIfMoved}>
      {(hovered || outcome) && <MarkButton outcome={outcome} disabled={marking} onClick={markUnlessDragged} />}
      {(hovered || muted) && <MuteButton muted={muted} disabled={muting} onClick={toggleMuteUnlessDragged} />}
      <button type="button" className="overlay-open" aria-label="Recording. Open Earshot Notes" onClick={openUnlessDragged}>
        <Waveform bars={wave.bars} />
      </button>
      {hovered && <StopButton disabled={stopping} onClick={stopUnlessDragged} />}
    </div>
  );
}

const OUTCOME_TEXT = { marked: "Moment marked.", failed: "The moment isn't marked." };

function MarkButton({ outcome, disabled, onClick }: { outcome: MarkOutcome | null; disabled: boolean; onClick: () => void }) {
  return (
    <>
      <button
        type="button"
        className="overlay-button overlay-mark"
        aria-label="Mark important moment"
        data-outcome={outcome?.kind}
        disabled={disabled}
        onClick={onClick}
      >
        <svg className="overlay-icon" viewBox="0 0 16 16" aria-hidden="true">
          <path className="overlay-bookmark" d="M3.5 1.5h9v13L8 11l-4.5 3.5z" />
          {outcome?.kind === "marked" && <path className="overlay-check" d="M5.5 6l2 2 3-3.5" />}
          {outcome?.kind === "failed" && <path d="M8 4v2.5M8 9v.01" />}
        </svg>
      </button>
      {outcome && (
        <span className="sr-only" role="status">
          {OUTCOME_TEXT[outcome.kind]}
        </span>
      )}
    </>
  );
}

function MuteButton({ muted, disabled, onClick }: { muted: boolean; disabled: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      className="overlay-button overlay-mute"
      aria-label="Mute your microphone"
      aria-pressed={muted}
      disabled={disabled}
      onClick={onClick}
    >
      <svg className="overlay-icon" viewBox="0 0 16 16" aria-hidden="true">
        <rect x="5.5" y="1.5" width="5" height="8" rx="2.5" />
        <path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" />
      </svg>
    </button>
  );
}

function StopButton({ disabled, onClick }: { disabled: boolean; onClick: () => void }) {
  return (
    <button type="button" className="overlay-button overlay-stop" aria-label="Stop recording" disabled={disabled} onClick={onClick}>
      <span className="overlay-stop-square" aria-hidden="true" />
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
