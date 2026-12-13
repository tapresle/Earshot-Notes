import React from "react";
import ReactDOM from "react-dom/client";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../App";
import { AppErrorBoundary, CrashScreen } from "../AppErrorBoundary";
import { scenes } from "./scenes";

const name = new URLSearchParams(window.location.search).get("scene") ?? "";
const scene = scenes[name];
const root = document.getElementById("root") as HTMLElement;

if (name === "crash") {
  ReactDOM.createRoot(root).render(<CrashScreen onReload={() => window.location.reload()} />);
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
  root.textContent = `Unknown scene "${name}". Scenes: ${[...Object.keys(scenes), "crash"].join(", ")}.`;
}
