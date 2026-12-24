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

const OVERLAY_SCENES = ["overlay", "overlay-hover", "overlay-muted", "overlay-marked", "overlay-mark-failed"];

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
    showOverlayHover?: (hovered?: boolean) => Promise<void>;
    showOverlayMuted?: () => Promise<void>;
  }
}

if (name === "crash") {
  ReactDOM.createRoot(root).render(<CrashScreen onReload={() => window.location.reload()} />);
} else if (OVERLAY_SCENES.includes(name)) {
  mockIPC(
    (command) => {
      if (command === "mark_moment" && name === "overlay-mark-failed") {
        throw { kind: "internal", message: "the disk is full" };
      }
      return command === "recording_muted" ? false : undefined;
    },
    { shouldMockEvents: true },
  );
  window.showOverlayLevels = async () => {
    for (const { me, them } of OVERLAY_LEVELS) {
      await emit("recording:level", { source: "me", rms: me });
      await emit("recording:level", { source: "them", rms: them });
    }
  };
  window.showOverlayHover = (hovered = true) => emit("overlay:hover", { hovered });
  window.showOverlayMuted = () => emit("recording:muted", { meetingId: 1, muted: true });
  ReactDOM.createRoot(root).render(
    <div className="preview-overlay">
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
  root.textContent = `Unknown scene "${name}". Scenes: ${[...Object.keys(scenes), "crash", ...OVERLAY_SCENES].join(", ")}.`;
}
