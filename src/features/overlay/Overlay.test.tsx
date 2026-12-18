import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { emit, fakeBackend, listenerCount, resetTauriMocks } from "../../testing/appSetup";
import { BAR_COUNT, MIN_HEIGHT } from "./levels";
import { Overlay, SILENT_AFTER_MS } from "./Overlay";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
const startDragging = vi.fn(async () => {});
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ startDragging }) }));

const LEVEL_INTERVAL_MS = 200;
const LATE_LEVEL_MS = LEVEL_INTERVAL_MS * 2;

beforeEach(() => {
  resetTauriMocks();
  startDragging.mockClear();
});

function heights(): number[] {
  const bars = document.querySelectorAll<HTMLElement>(".overlay-bar");
  return [...bars].map((bar) => Number.parseFloat(bar.style.height) / 100);
}

async function renderOverlay() {
  const backend = fakeBackend();
  render(<Overlay random={() => 1} />);
  const button = await screen.findByRole("button", { name: "Recording. Open Earshot Notes" });
  await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(1));
  return { backend, button };
}

describe("Overlay", () => {
  it("draws one waveform", async () => {
    await renderOverlay();

    expect(document.querySelectorAll(".overlay-wave")).toHaveLength(1);
    expect(heights()).toHaveLength(BAR_COUNT);
  });

  it("draws the louder source as the newest bar", async () => {
    await renderOverlay();

    emit("recording:level", { source: "me", rms: 0.0001 });
    emit("recording:level", { source: "them", rms: 0.5 });
    emit("recording:level", { source: "me", rms: 0.0001 });

    expect(heights().at(-1)).toBe(1);
    expect(heights().slice(0, -1).every((height) => height === MIN_HEIGHT)).toBe(true);
  });

  it("drops to silence when the levels stop", async () => {
    await renderOverlay();
    vi.useFakeTimers();
    try {
      emit("recording:level", { source: "me", rms: 0.5 });
      emit("recording:level", { source: "me", rms: 0.5 });

      act(() => vi.advanceTimersByTime(SILENT_AFTER_MS));

      expect(heights().every((height) => height === MIN_HEIGHT)).toBe(true);
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps the bars while levels keep coming", async () => {
    await renderOverlay();
    vi.useFakeTimers();
    try {
      emit("recording:level", { source: "me", rms: 0.5 });
      act(() => vi.advanceTimersByTime(SILENT_AFTER_MS - 50));
      emit("recording:level", { source: "me", rms: 0.5 });
      act(() => vi.advanceTimersByTime(SILENT_AFTER_MS - 50));
      emit("recording:level", { source: "me", rms: 0.5 });

      expect(heights().slice(-2)).toEqual([1, 1]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps the bars when a level arrives late", async () => {
    await renderOverlay();
    vi.useFakeTimers();
    try {
      emit("recording:level", { source: "me", rms: 0.5 });
      act(() => vi.advanceTimersByTime(LATE_LEVEL_MS));
      emit("recording:level", { source: "me", rms: 0.5 });
      act(() => vi.advanceTimersByTime(LATE_LEVEL_MS));
      emit("recording:level", { source: "me", rms: 0.5 });

      expect(heights().slice(-2)).toEqual([1, 1]);
    } finally {
      vi.useRealTimers();
    }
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
