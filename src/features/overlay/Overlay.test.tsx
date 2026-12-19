import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import overlayHover from "../../../src-tauri/tests/fixtures/shared/overlay-hover.json";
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
  await vi.waitFor(() => expect(listenerCount("overlay:hover")).toBe(1));
  return { backend, button };
}

const [growsDown, growsUp, shrinks] = overlayHover;

function stopButton() {
  return screen.queryByRole("button", { name: "Stop recording" });
}

async function hoverOverlay() {
  const rendered = await renderOverlay();
  emit("overlay:hover", growsDown);
  const stop = await screen.findByRole("button", { name: "Stop recording" });
  return { ...rendered, stop };
}

function comesAfter(later: Element, earlier: Element) {
  return Boolean(earlier.compareDocumentPosition(later) & Node.DOCUMENT_POSITION_FOLLOWING);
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

  it("shows no stop button until the mouse is over the overlay", async () => {
    await renderOverlay();

    expect(stopButton()).toBeNull();
  });

  it("shows the stop button below the waveform when the overlay grows down", async () => {
    const { button } = await renderOverlay();

    emit("overlay:hover", growsDown);

    const stop = await screen.findByRole("button", { name: "Stop recording" });
    expect(comesAfter(stop, button)).toBe(true);
  });

  it("shows the stop button above the waveform when the overlay grows up", async () => {
    const { button } = await renderOverlay();

    emit("overlay:hover", growsUp);

    const stop = await screen.findByRole("button", { name: "Stop recording" });
    expect(comesAfter(button, stop)).toBe(true);
  });

  it("keeps the waveform at the bottom while the overlay grows up and shrinks back", async () => {
    await renderOverlay();
    const overlay = document.querySelector(".overlay") as HTMLElement;

    emit("overlay:hover", growsUp);
    await screen.findByRole("button", { name: "Stop recording" });
    expect(overlay).toHaveClass("overlay-from-bottom");

    emit("overlay:hover", shrinks);
    await vi.waitFor(() => expect(stopButton()).toBeNull());
    expect(overlay).toHaveClass("overlay-from-bottom");
  });

  it("keeps the waveform at the top when the overlay grows down", async () => {
    await renderOverlay();
    const overlay = document.querySelector(".overlay") as HTMLElement;
    emit("overlay:hover", growsUp);
    emit("overlay:hover", shrinks);

    emit("overlay:hover", growsDown);

    await screen.findByRole("button", { name: "Stop recording" });
    expect(overlay).not.toHaveClass("overlay-from-bottom");
  });

  it("hides the stop button when the mouse leaves", async () => {
    await hoverOverlay();

    emit("overlay:hover", shrinks);

    await vi.waitFor(() => expect(stopButton()).toBeNull());
  });

  it("stops the recording on a click, and doesn't open the main window", async () => {
    const { backend, stop } = await hoverOverlay();
    backend.state.recording = 1;

    await userEvent.setup().click(stop);

    await vi.waitFor(() => expect(backend.state.overlayStops).toBe(1));
    expect(backend.state.recording).toBeNull();
    expect(backend.state.mainWindowShown).toBe(0);
  });

  it("moves the overlay on a drag from the stop button, and doesn't stop the recording", async () => {
    const { backend, stop } = await hoverOverlay();
    const user = userEvent.setup();

    await user.pointer([
      { keys: "[MouseLeft>]", target: stop, coords: { clientX: 10, clientY: 50 } },
      { target: stop, coords: { clientX: 10, clientY: 70 } },
      { keys: "[/MouseLeft]", target: stop, coords: { clientX: 10, clientY: 70 } },
    ]);

    expect(startDragging).toHaveBeenCalledTimes(1);
    expect(backend.state.overlayStops).toBe(0);
  });

  it("sends one stop while a stop is still running", async () => {
    const { backend, stop } = await hoverOverlay();
    let finish = () => {};
    backend.state.overlayStopDone = new Promise((resolve) => {
      finish = resolve;
    });
    const user = userEvent.setup();

    await user.click(stop);
    await user.click(stop);

    expect(backend.state.overlayStops).toBe(1);
    expect(stop).toBeDisabled();
    await act(async () => finish());
  });

  it("lets you stop again after a stop fails", async () => {
    const { backend, stop } = await hoverOverlay();
    backend.state.overlayStopError = { kind: "internal", message: "the recorder is stuck" };
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    const user = userEvent.setup();

    await user.click(stop);
    await vi.waitFor(() => expect(stop).toBeEnabled());
    backend.state.overlayStopError = null;
    await user.click(stop);

    await vi.waitFor(() => expect(backend.state.overlayStops).toBe(2));
    expect(logged).toHaveBeenCalledWith("couldn't stop the recording", expect.anything());
    logged.mockRestore();
  });

  it("stops listening for levels and hover when it closes", async () => {
    const { unmount } = render(<Overlay />);
    fakeBackend();
    await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(1));
    await vi.waitFor(() => expect(listenerCount("overlay:hover")).toBe(1));

    unmount();

    await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(0));
    await vi.waitFor(() => expect(listenerCount("overlay:hover")).toBe(0));
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("show_main_window", undefined);
  });
});
