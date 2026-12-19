import React from "react";
import ReactDOM from "react-dom/client";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../App";
import { AppErrorBoundary, CrashScreen } from "../AppErrorBoundary";
import { Overlay } from "../features/overlay/Overlay";
import { scenes } from "./scenes";

const name = new URLSearchParams(window.location.search).get("scene") ?? "";
const scene = scenes[name];
const root = document.getElementById("root") as HTMLElement;

const OVERLAY_LEVELS = [
  { me: 0.004, them: 0.002 },
  { me: 0.03, them: 0.001 },
  { me: 0.12, them: 0.01 },
  { me: 0.002, them: 0.06 },
  { me: 0.5, them: 0.02 },
  { me: 0.001, them: 0.002 },
];

declare global {
  interface Window {
    showOverlayLevels?: () => Promise<void>;
    showOverlayStopButton?: () => Promise<void>;
  }
}

if (name === "crash") {
  ReactDOM.createRoot(root).render(<CrashScreen onReload={() => window.location.reload()} />);
} else if (name === "overlay" || name === "overlay-stop") {
  mockIPC(() => undefined, { shouldMockEvents: true });
  window.showOverlayLevels = async () => {
    for (const { me, them } of OVERLAY_LEVELS) {
      await emit("recording:level", { source: "me", rms: me });
      await emit("recording:level", { source: "them", rms: them });
    }
  };
  window.showOverlayStopButton = () => emit("overlay:hover", { stopButton: "below", waveformAt: "top" });
  ReactDOM.createRoot(root).render(
    <div className={name === "overlay-stop" ? "preview-overlay preview-overlay-stop" : "preview-overlay"}>
      <Overlay random={() => 0.75} />
    </div>,
  );
} else if (scene) {
  const backend = scene();
  mockIPC((command, args) => backend.handle(command, args), { shouldMockEvents: true });
  ReactDOM.createRoot(root).render(
    <React.StrictMode>
      <AppErrorBoundary>
        <App />
      </AppErrorBoundary>
    </React.StrictMode>,
  );
} else {
  root.textContent = `Unknown scene "${name}". Scenes: ${[...Object.keys(scenes), "crash", "overlay", "overlay-stop"].join(", ")}.`;
}
