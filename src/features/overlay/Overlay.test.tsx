import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import overlayHover from "../../../src-tauri/tests/fixtures/shared/overlay-hover.json";
import { emit, fakeBackend, listenerCount, resetTauriMocks } from "../../testing/appSetup";
import { BAR_COUNT, MIN_HEIGHT } from "./levels";
import { OUTCOME_MS } from "../marks/useMarkMoment";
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
  await vi.waitFor(() => expect(listenerCount("recording:muted")).toBe(1));
  return { backend, button };
}

const [hovered, left] = overlayHover;

function stopButton() {
  return screen.queryByRole("button", { name: "Stop recording" });
}

function muteButton() {
  return screen.queryByRole("button", { name: "Mute your microphone" });
}

function markButton() {
  return screen.queryByRole("button", { name: "Mark important moment" });
}

async function hoverOverlay() {
  const rendered = await renderOverlay();
  emit("overlay:hover", hovered);
  const stop = await screen.findByRole("button", { name: "Stop recording" });
  const mute = muteButton() as HTMLElement;
  const mark = markButton() as HTMLElement;
  return { ...rendered, stop, mute, mark };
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

  it("shows only the waveform until the mouse is over the overlay", async () => {
    await renderOverlay();

    expect(stopButton()).toBeNull();
    expect(muteButton()).toBeNull();
    expect(markButton()).toBeNull();
  });

  it("shows mark above mute while the mouse is over the overlay", async () => {
    const { mark, mute } = await hoverOverlay();

    expect(comesAfter(mute, mark)).toBe(true);
  });

  it("marks the moment on a click, confirms it, and doesn't open the main window", async () => {
    const { backend, mark } = await hoverOverlay();
    backend.state.recording = 1;
    backend.state.audioMs = 65_000;

    await userEvent.setup().click(mark);

    expect(await screen.findByRole("status")).toHaveTextContent("Moment marked.");
    expect(mark).toHaveAttribute("data-outcome", "marked");
    expect(backend.state.marks).toMatchObject([{ meetingId: 1, atMs: 65_000 }]);
    expect(backend.state.mainWindowShown).toBe(0);
  });

  it("keeps the confirmation after the mouse leaves, and then hides it", async () => {
    const { backend, mark } = await hoverOverlay();
    backend.state.recording = 1;
    vi.useFakeTimers();
    try {
      await act(async () => mark.click());
      emit("overlay:hover", left);
      expect(screen.getByRole("status")).toHaveTextContent("Moment marked.");

      act(() => vi.advanceTimersByTime(OUTCOME_MS));

      expect(markButton()).toBeNull();
      expect(screen.queryByRole("status")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows a failure, not a confirmation, when the mark isn't saved, and then lets you try again", async () => {
    const { backend, mark } = await hoverOverlay();
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.useFakeTimers();
    try {
      await act(async () => mark.click());
      expect(screen.getByRole("status")).toHaveTextContent("The moment isn't marked.");
      expect(mark).toHaveAttribute("data-outcome", "failed");

      act(() => vi.advanceTimersByTime(OUTCOME_MS));

      expect(screen.queryByRole("status")).toBeNull();
      expect(mark).toBeEnabled();
      expect(backend.state.marks).toEqual([]);
      expect(logged).toHaveBeenCalledWith("couldn't mark the moment", expect.anything());
    } finally {
      vi.useRealTimers();
      logged.mockRestore();
    }
  });

  it("moves the overlay on a drag from the mark button, and marks nothing", async () => {
    const { backend, mark } = await hoverOverlay();
    backend.state.recording = 1;
    const user = userEvent.setup();

    await user.pointer([
      { keys: "[MouseLeft>]", target: mark, coords: { clientX: 10, clientY: 10 } },
      { target: mark, coords: { clientX: 10, clientY: 30 } },
      { keys: "[/MouseLeft]", target: mark, coords: { clientX: 10, clientY: 30 } },
    ]);

    expect(startDragging).toHaveBeenCalledTimes(1);
    expect(backend.state.marks).toEqual([]);
  });

  it("sends one mark while a mark is still being saved", async () => {
    const { backend, mark } = await hoverOverlay();
    backend.state.recording = 1;
    let finish = () => {};
    backend.state.markDone = new Promise((resolve) => {
      finish = resolve;
    });
    const user = userEvent.setup();

    await user.click(mark);
    await user.click(mark);
    expect(mark).toBeDisabled();
    await act(async () => finish());

    await vi.waitFor(() => expect(mark).toBeEnabled());
    expect(backend.state.marks).toHaveLength(1);
  });

  it("shows mute above and stop below the waveform while the mouse is over the overlay", async () => {
    const { button } = await renderOverlay();

    emit("overlay:hover", hovered);

    const stop = await screen.findByRole("button", { name: "Stop recording" });
    const mute = screen.getByRole("button", { name: "Mute your microphone" });
    expect(comesAfter(button, mute)).toBe(true);
    expect(comesAfter(stop, button)).toBe(true);
    expect(mute).toHaveAttribute("aria-pressed", "false");
  });

  it("hides every button when the mouse leaves", async () => {
    await hoverOverlay();

    emit("overlay:hover", left);

    await vi.waitFor(() => expect(stopButton()).toBeNull());
    expect(muteButton()).toBeNull();
    expect(markButton()).toBeNull();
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

  it("mutes your microphone on a click, and doesn't open the main window", async () => {
    const { backend, mute } = await hoverOverlay();
    backend.state.recording = 1;

    await userEvent.setup().click(mute);

    await vi.waitFor(() => expect(backend.state.muted).toBe(true));
    expect(backend.state.muteRequests).toEqual([true]);
    expect(backend.state.mainWindowShown).toBe(0);
  });

  it("unmutes your microphone on a click while muted", async () => {
    const { backend, mute } = await hoverOverlay();
    backend.state.recording = 1;
    backend.state.muted = true;
    emit("recording:muted", { meetingId: 1, muted: true });
    await vi.waitFor(() => expect(mute).toHaveAttribute("aria-pressed", "true"));

    await userEvent.setup().click(mute);

    await vi.waitFor(() => expect(backend.state.muted).toBe(false));
    expect(backend.state.muteRequests).toEqual([false]);
  });

  it("moves the overlay on a drag from the mute button, and doesn't change the mute", async () => {
    const { backend, mute } = await hoverOverlay();
    backend.state.recording = 1;
    const user = userEvent.setup();

    await user.pointer([
      { keys: "[MouseLeft>]", target: mute, coords: { clientX: 10, clientY: 10 } },
      { target: mute, coords: { clientX: 10, clientY: 30 } },
      { keys: "[/MouseLeft]", target: mute, coords: { clientX: 10, clientY: 30 } },
    ]);

    expect(startDragging).toHaveBeenCalledTimes(1);
    expect(backend.state.muteRequests).toEqual([]);
  });

  it("sends one mute while a mute is still running", async () => {
    const { backend, mute } = await hoverOverlay();
    backend.state.recording = 1;
    let finish = () => {};
    backend.state.muteDone = new Promise((resolve) => {
      finish = resolve;
    });
    const user = userEvent.setup();

    await user.click(mute);
    await user.click(mute);

    expect(backend.state.muteRequests).toEqual([true]);
    expect(mute).toBeDisabled();
    await act(async () => finish());
    await vi.waitFor(() => expect(mute).toBeEnabled());
  });

  it("logs a mute that fails and lets you try again", async () => {
    const { backend, mute } = await hoverOverlay();
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    const user = userEvent.setup();

    await user.click(mute);
    await vi.waitFor(() => expect(mute).toBeEnabled());
    backend.state.recording = 1;
    await user.click(mute);

    await vi.waitFor(() => expect(backend.state.muted).toBe(true));
    expect(logged).toHaveBeenCalledWith("couldn't mute your microphone", expect.anything());
    logged.mockRestore();
  });

  it("keeps the mute button showing and pressed while muted", async () => {
    await renderOverlay();

    emit("recording:muted", { meetingId: 1, muted: true });

    const mute = await screen.findByRole("button", { name: "Mute your microphone" });
    expect(mute).toHaveAttribute("aria-pressed", "true");
    expect(stopButton()).toBeNull();
  });

  it("keeps the mute button showing after the mouse leaves while muted", async () => {
    await hoverOverlay();
    emit("recording:muted", { meetingId: 1, muted: true });

    emit("overlay:hover", left);

    await vi.waitFor(() => expect(stopButton()).toBeNull());
    expect(muteButton()).toHaveAttribute("aria-pressed", "true");
  });

  it("hides the mute button once the mute turns off and the mouse is away", async () => {
    await renderOverlay();
    emit("recording:muted", { meetingId: 1, muted: true });
    await screen.findByRole("button", { name: "Mute your microphone" });

    emit("recording:muted", { meetingId: 1, muted: false });

    await vi.waitFor(() => expect(muteButton()).toBeNull());
  });

  it("shows a mute that was on before it opened", async () => {
    const backend = fakeBackend();
    backend.state.recording = 1;
    backend.state.muted = true;

    render(<Overlay random={() => 1} />);

    const mute = await screen.findByRole("button", { name: "Mute your microphone" });
    expect(mute).toHaveAttribute("aria-pressed", "true");
  });

  it("keeps a newer mute when the first read answers late", async () => {
    const backend = fakeBackend();
    backend.state.recording = 1;
    backend.state.muted = true;
    let answer = (_muted: boolean) => {};
    const read = new Promise<boolean>((resolve) => {
      answer = resolve;
    });
    backend.state.mutedRead = read;
    render(<Overlay random={() => 1} />);
    await vi.waitFor(() => expect(listenerCount("recording:muted")).toBe(1));

    emit("recording:muted", { meetingId: 1, muted: false });
    await act(async () => answer(true));

    expect(muteButton()).toBeNull();
  });

  it("stops listening for levels, hover, and the mute when it closes", async () => {
    fakeBackend();
    const { unmount } = render(<Overlay />);
    await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(1));
    await vi.waitFor(() => expect(listenerCount("overlay:hover")).toBe(1));

    unmount();

    await vi.waitFor(() => expect(listenerCount("recording:level")).toBe(0));
    await vi.waitFor(() => expect(listenerCount("overlay:hover")).toBe(0));
    await vi.waitFor(() => expect(listenerCount("recording:muted")).toBe(0));
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("show_main_window", undefined);
  });
});
