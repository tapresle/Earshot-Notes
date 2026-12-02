import { StrictMode } from "react";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { MeetingDetail } from "./lib/api";
import { chatExchange, createFakeBackend, seedMeeting, testModel } from "./testing/fakeBackend";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

function fakeBackend(seed: MeetingDetail[] = []) {
  const backend = createFakeBackend(seed);
  vi.mocked(invoke).mockImplementation(backend.handle);
  return backend;
}

function renderStrict() {
  render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

function sidebar() {
  return screen.getByRole("navigation", { name: "Meetings" });
}

function calls(command: string) {
  return vi.mocked(invoke).mock.calls.filter(([name]) => name === command);
}

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  vi.mocked(listen).mockImplementation(async () => () => {});
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("App under StrictMode", () => {
  it("starts recording a new meeting once", async () => {
    const backend = fakeBackend();
    backend.state.recordNewMeetings = true;
    const user = userEvent.setup();
    renderStrict();

    await user.click(await screen.findByRole("button", { name: "New meeting" }));

    expect(await screen.findByRole("button", { name: "Stop recording" })).toBeInTheDocument();
    expect(calls("start_recording")).toHaveLength(1);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows why a new meeting couldn't record only until you leave it", async () => {
    const backend = fakeBackend([seedMeeting(1, "Design sync")]);
    backend.state.recordNewMeetings = true;
    backend.state.startError = { kind: "unavailable", message: "microphone access is off" };
    const user = userEvent.setup();
    renderStrict();
    await user.click(await screen.findByRole("button", { name: "New meeting" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Microphone access is off.");

    await user.click(within(sidebar()).getByRole("button", { name: /Design sync/ }));
    await user.click(within(sidebar()).getByRole("button", { name: /Untitled meeting/ }));

    expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(calls("start_recording")).toHaveLength(1);
  });

  it("shows why a new meeting couldn't record when you come back before seeing it", async () => {
    const backend = fakeBackend([seedMeeting(1, "Design sync")]);
    backend.state.recordNewMeetings = true;
    backend.state.startError = { kind: "unavailable", message: "microphone access is off" };
    let release = () => {};
    const released = new Promise<void>((resolve) => (release = resolve));
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      if (command === "start_recording") await released;
      return backend.handle(command, args);
    });
    const user = userEvent.setup();
    renderStrict();
    await user.click(await screen.findByRole("button", { name: "New meeting" }));
    expect(await screen.findByRole("button", { name: "Starting…" })).toBeDisabled();

    await user.click(within(sidebar()).getByRole("button", { name: /Design sync/ }));
    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");
    await act(async () => release());
    await user.click(within(sidebar()).getByRole("button", { name: /Untitled meeting/ }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Microphone access is off.");
    expect(calls("start_recording")).toHaveLength(1);
  });

  it("opens the delete dialog once, with Cancel focused", async () => {
    fakeBackend([seedMeeting(1, "Retro")]);
    const showModal = vi.spyOn(HTMLDialogElement.prototype, "showModal");
    const user = userEvent.setup();
    renderStrict();
    await user.click(await within(sidebar()).findByRole("button", { name: /Retro/ }));

    await user.click(await screen.findByRole("button", { name: "Delete" }));

    const dialog = screen.getByRole("dialog", { name: "Delete “Retro”?" });
    expect(showModal).toHaveBeenCalledTimes(1);
    expect(dialog).toHaveAttribute("open");
    expect(within(dialog).getByRole("button", { name: "Cancel" })).toHaveFocus();
  });

  it("selects the cited passage in My notes as soon as the notes panel shows", async () => {
    const backend = fakeBackend([seedMeeting(1, "Sync", "- Hiring: two roles\n- Launch: May 4\n")]);
    backend.state.model = testModel();
    backend.state.chats.set(
      1,
      chatExchange(1, 1, "When?", "May 4 [N1].", [{ kind: "notes", label: "N1", text: "- Launch: May 4" }]),
    );
    const user = userEvent.setup();
    renderStrict();
    await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
    await user.click(await screen.findByRole("tab", { name: "Chat" }));
    const notes = screen.getByLabelText("Meeting notes") as HTMLTextAreaElement;
    const panelHiddenAtFocus: boolean[] = [];
    vi.spyOn(notes, "focus").mockImplementation(function (this: HTMLTextAreaElement) {
      panelHiddenAtFocus.push(this.closest("[role=tabpanel]")!.hasAttribute("hidden"));
      HTMLElement.prototype.focus.call(this);
    });

    fireEvent.click(await screen.findByRole("button", { name: "Show this in My notes" }));

    expect(panelHiddenAtFocus).toEqual([false]);
    expect(notes).toHaveFocus();
    expect(notes.value.slice(notes.selectionStart, notes.selectionEnd)).toBe("- Launch: May 4");
  });
});
