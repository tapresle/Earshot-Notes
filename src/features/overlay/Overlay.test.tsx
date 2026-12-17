import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { emit, fakeBackend, listenerCount, resetTauriMocks } from "../../testing/appSetup";
import { MIN_HEIGHT } from "./levels";
import { Overlay } from "./Overlay";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
const startDragging = vi.fn(async () => {});
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ startDragging }) }));

beforeEach(() => {
  resetTauriMocks();
  startDragging.mockClear();
});

function heights(source: "me" | "them"): number[] {
  const bars = document.querySelectorAll<HTMLElement>(`[data-source="${source}"] .overlay-bar`);
  return [...bars].map((bar) => Number.parseFloat(bar.style.height) / 100);
}

async function renderOverlay() {
  const backend = fakeBackend();
  render(<Overlay />);
  const button = await screen.findByRole("button", { name: "Recording. Open Earshot Notes" });
  await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(1));
  return { backend, button };
}

describe("Overlay", () => {
  it("draws the newest microphone level as the last bar of its waveform", async () => {
    await renderOverlay();

    emit("recording:level", { source: "me", rms: 0.5 });

    expect(heights("me").at(-1)).toBe(1);
    expect(heights("me").slice(0, -1).every((height) => height === MIN_HEIGHT)).toBe(true);
  });

  it("draws each source in its own waveform", async () => {
    await renderOverlay();

    emit("recording:level", { source: "them", rms: 0.5 });

    expect(heights("them").at(-1)).toBe(1);
    expect(heights("me").every((height) => height === MIN_HEIGHT)).toBe(true);
  });

  it("opens the main window on a click", async () => {
    const { backend, button } = await renderOverlay();

    await userEvent.setup().click(button);

    expect(backend.state.mainWindowShown).toBe(1);
    expect(startDragging).not.toHaveBeenCalled();
  });

  it("moves the overlay on a drag, and doesn't open the main window", async () => {
    const { backend, button } = await renderOverlay();
    const user = userEvent.setup();

    await user.pointer([
      { keys: "[MouseLeft>]", target: button, coords: { clientX: 10, clientY: 10 } },
      { target: button, coords: { clientX: 10, clientY: 30 } },
      { keys: "[/MouseLeft]", target: button, coords: { clientX: 10, clientY: 30 } },
    ]);

    expect(startDragging).toHaveBeenCalledTimes(1);
    expect(backend.state.mainWindowShown).toBe(0);
  });

  it("treats a tiny movement during a click as a click", async () => {
    const { backend, button } = await renderOverlay();
    const user = userEvent.setup();

    await user.pointer([
      { keys: "[MouseLeft>]", target: button, coords: { clientX: 10, clientY: 10 } },
      { target: button, coords: { clientX: 11, clientY: 11 } },
      { keys: "[/MouseLeft]", target: button, coords: { clientX: 11, clientY: 11 } },
    ]);

    expect(startDragging).not.toHaveBeenCalled();
    expect(backend.state.mainWindowShown).toBe(1);
  });

  it("stops listening for levels when it closes", async () => {
    const { unmount } = render(<Overlay />);
    fakeBackend();
    await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(1));

    unmount();

    await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(0));
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("show_main_window", undefined);
  });
});
