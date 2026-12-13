import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { seedMeeting } from "./testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "./testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("error fragments from the core", () => {
  const fragment = "the disk is full: no space left on device";
  const shown = "The disk is full: no space left on device.";

  async function openMeeting() {
    const backend = fakeBackend([seedMeeting(1, "Sync")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
    await screen.findByRole("tab", { name: "My notes" });
    return { backend, user };
  }

  it("shows a recording issue as a sentence", async () => {
    const { user } = await openMeeting();
    await user.click(screen.getByRole("button", { name: "Start recording" }));
    await screen.findByRole("button", { name: "Stop recording" });

    emit("recording:issue", { meetingId: 1, source: "me", message: fragment });

    expect((await screen.findByRole("alert")).textContent).toBe(shown);
  });

  it("shows a failed command as the same sentence", async () => {
    const { backend, user } = await openMeeting();
    backend.state.startError = { kind: "unavailable", message: fragment };

    await user.click(screen.getByRole("button", { name: "Start recording" }));

    expect((await screen.findByRole("alert")).textContent).toBe(shown);
  });

  it("shows a failed model download as the same sentence", async () => {
    const { user } = await openMeeting();
    await user.click(screen.getByRole("tab", { name: "Summary" }));
    await screen.findByRole("group", { name: "Qwen3.5 4B" });

    emit("model:download-failed", { modelId: "qwen3.5-4b-q4_k_m", message: fragment, cancelled: false });

    expect((await screen.findByRole("alert")).textContent).toBe(shown);
  });

  it("shows a failed transcription model download as the same sentence", async () => {
    const { user } = await openMeeting();
    await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Transcription" });

    emit("transcription:download-failed", { modelId: "whisper", message: fragment, cancelled: false });

    expect((await screen.findByRole("alert")).textContent).toBe(shown);
  });
});
