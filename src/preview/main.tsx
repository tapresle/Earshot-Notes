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

const OVERLAY_LEVELS = {
  me: [0.004, 0.03, 0.12, 0.05, 0.2],
  them: [0.002, 0.001, 0.01, 0.06, 0.02],
};

declare global {
  interface Window {
    showOverlayLevels?: () => Promise<void>;
  }
}

if (name === "crash") {
  ReactDOM.createRoot(root).render(<CrashScreen onReload={() => window.location.reload()} />);
} else if (name === "overlay") {
  mockIPC(() => undefined, { shouldMockEvents: true });
  window.showOverlayLevels = async () => {
    for (const [source, levels] of Object.entries(OVERLAY_LEVELS)) {
      for (const rms of levels) await emit("recording:level", { source, rms });
    }
  };
  ReactDOM.createRoot(root).render(
    <div className="preview-overlay">
      <Overlay />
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
  root.textContent = `Unknown scene "${name}". Scenes: ${[...Object.keys(scenes), "crash", "overlay"].join(", ")}.`;
}
