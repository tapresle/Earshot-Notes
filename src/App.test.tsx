import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { CONSENT_NOTICE } from "./features/recording/consent";
import { showSegment } from "./features/transcript/showSegment";
import type { MeetingDetail, MeetingOpen } from "./lib/api";
import chatQuestion from "../src-tauri/tests/fixtures/shared/chat-question.json";
import speakerLabels from "../src-tauri/tests/fixtures/shared/speaker-labels.json";
import meetingOpen from "../src-tauri/tests/fixtures/shared/meeting-open.json";
import {
  chatExchange,
  FAKE_DEFAULT_INSTRUCTIONS,
  FAKE_READING_RULES,
  savedSummary,
  seedMeeting,
  segment,
  testModel,
} from "./testing/fakeBackend";
import { emit, fakeBackend, listenerCount, resetTauriMocks, sidebar } from "./testing/appSetup";
import { nth } from "./testing/nth";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

async function settleBackendCalls() {
  await act(() => Promise.allSettled(vi.mocked(invoke).mock.results.map((result) => result.value)));
}

beforeEach(resetTauriMocks);

describe("App", () => {
  it("shows the first-meeting empty state when there are no meetings", async () => {
    fakeBackend();
    render(<App />);

    expect(await screen.findByRole("heading", { name: "Start your first meeting" })).toBeInTheDocument();
    expect(within(sidebar()).getByText("Your meetings appear here.")).toBeInTheDocument();
  });

  it("creates a meeting and opens it", async () => {
    fakeBackend();
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "New meeting" }));

    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Untitled meeting");
    expect(within(sidebar()).getByRole("button", { name: /Untitled meeting/, current: "page" })).toBeInTheDocument();
  });

  describe("meeting menu", () => {
    const item = (title: string) => within(sidebar()).getByRole("button", { name: new RegExp(`^${title},`) });
    const rightClick = (user: ReturnType<typeof userEvent.setup>, target: Element) =>
      user.pointer({ keys: "[MouseRight]", target });
    const menuItems = () => within(screen.getByRole("menu")).getAllByRole("menuitem").map((m) => m.textContent);

    async function start(seed: MeetingDetail[]) {
      const backend = fakeBackend(seed);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: new RegExp(`^${nth(seed, 0).title},`) });
      return { backend, user };
    }

    it("offers export and delete for one meeting instead of the webview's menu", async () => {
      const { user } = await start([seedMeeting(1, "Design sync")]);
      const meeting = item("Design sync");

      const shown = fireEvent.contextMenu(meeting);

      expect(shown).toBe(false);
      expect(screen.getByRole("menu", { name: "Design sync" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Export", "Delete"]);
      expect(screen.getByRole("menuitem", { name: "Export" })).toHaveFocus();
      await user.keyboard("{Escape}");
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(meeting).toHaveFocus();
    });

    it("exports a meeting to the file you pick, as its Export button does", async () => {
      const { backend, user } = await start([seedMeeting(1, "Design sync")]);
      backend.state.pick = "/Users/me/Documents/design.md";
      await rightClick(user, item("Design sync"));

      await user.click(screen.getByRole("menuitem", { name: "Export" }));

      expect(backend.state.dialogs).toEqual(["save 2026-10-03-meeting-1.md"]);
      expect(await within(sidebar()).findByText("/Users/me/Documents/design.md")).toBeInTheDocument();
      expect(backend.state.savedTo).toBe("/Users/me/Documents/design.md");
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(item("Design sync")).toHaveFocus();
    });

    it("deletes a meeting that isn't open after you confirm, and keeps the open one", async () => {
      const { backend, user } = await start([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      await user.click(item("Design sync"));
      await rightClick(user, item("Retro"));

      await user.click(screen.getByRole("menuitem", { name: "Delete" }));
      const dialog = screen.getByRole("dialog", { name: "Delete “Retro”?" });
      expect(within(dialog).getByRole("button", { name: "Cancel" })).toHaveFocus();
      await user.click(within(dialog).getByRole("button", { name: "Delete meeting" }));

      await waitFor(() => expect(backend.has(2)).toBe(false));
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(within(sidebar()).queryByRole("button", { name: /^Retro,/ })).not.toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Design sync");
    });

    it("keeps the meeting when you cancel the delete", async () => {
      const { backend, user } = await start([seedMeeting(1, "Design sync")]);
      await rightClick(user, item("Design sync"));
      await user.click(screen.getByRole("menuitem", { name: "Delete" }));

      await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(backend.has(1)).toBe(true);
      expect(item("Design sync")).toBeInTheDocument();
    });

    it("only exports a multi-selection, to the folder you pick", async () => {
      const { backend, user } = await start([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      backend.state.pick = "/tmp/out";
      await user.click(item("One"));
      await user.keyboard("{Meta>}");
      await user.click(item("Three"));
      await user.keyboard("{/Meta}");

      await rightClick(user, item("Three"));

      expect(screen.getByRole("menu", { name: "2 selected meetings" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Export 2 meetings"]);
      await user.click(screen.getByRole("menuitem", { name: "Export 2 meetings" }));
      expect(await within(sidebar()).findByText(/Exported 2 meetings/)).toBeInTheDocument();
      expect(backend.state.exports[0]?.ids).toEqual([1, 3]);
    });

    it("acts on one meeting when you right-click outside the selection", async () => {
      const { user } = await start([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      await user.click(item("One"));
      await user.keyboard("{Meta>}");
      await user.click(item("Three"));
      await user.keyboard("{/Meta}");

      await rightClick(user, item("Two"));

      expect(screen.getByRole("menu", { name: "Two" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Export", "Delete"]);
    });

    it("opens from the keyboard and moves with the arrow keys", async () => {
      const { user } = await start([seedMeeting(1, "Design sync")]);
      item("Design sync").focus();

      await user.keyboard("{Shift>}{F10}{/Shift}");

      expect(screen.getByRole("menuitem", { name: "Export" })).toHaveFocus();
      await user.keyboard("{ArrowDown}");
      expect(screen.getByRole("menuitem", { name: "Delete" })).toHaveFocus();
      await user.keyboard("{ArrowDown}");
      expect(screen.getByRole("menuitem", { name: "Export" })).toHaveFocus();
      await user.keyboard("{ArrowUp}{Enter}");
      expect(screen.getByRole("dialog", { name: "Delete “Design sync”?" })).toBeInTheDocument();
    });

    it("closes when you click elsewhere", async () => {
      const { user } = await start([seedMeeting(1, "Design sync")]);
      await rightClick(user, item("Design sync"));

      await user.click(screen.getByRole("button", { name: "New meeting" }));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });
  });

  describe("transcript pane", () => {
    const transcriptPane = () => screen.queryByRole("complementary", { name: "Transcript" });

    async function openSettingsFrom(title: string) {
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: new RegExp(title) }));
      await screen.findByLabelText("Meeting title");
      expect(transcriptPane()).toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { level: 1, name: "Settings" });
      return user;
    }

    it("hides while Settings is open and returns with the meeting you click", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")], [segment(1, 1, "me", 0, "Ship it.")]);
      const user = await openSettingsFrom("Design sync");

      expect(transcriptPane()).not.toBeInTheDocument();

      await user.click(within(sidebar()).getByRole("button", { name: /Design sync/ }));
      expect(await within(transcriptPane()!).findByText("Ship it.")).toBeInTheDocument();
    });

    it("returns for another meeting you click", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")], [segment(2, 2, "them", 0, "Fix the build.")]);
      const user = await openSettingsFrom("Design sync");

      await user.click(within(sidebar()).getByRole("button", { name: /Retro/ }));

      expect(await within(transcriptPane()!).findByText("Fix the build.")).toBeInTheDocument();
    });

    it("returns with a new meeting", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = await openSettingsFrom("Design sync");

      await user.click(screen.getByRole("button", { name: "New meeting" }));

      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Untitled meeting");
      expect(transcriptPane()).toBeInTheDocument();
    });

    it("returns when a recording started from the menu bar opens its meeting", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      await openSettingsFrom("Design sync");
      const meeting = (await backend.handle("create_meeting", {})) as MeetingDetail;
      backend.state.recording = meeting.id;

      emit("recording:changed", { meetingId: meeting.id });

      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Untitled meeting");
      expect(transcriptPane()).toBeInTheDocument();
    });

    it("hides while the setup checklist is open", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = await openSettingsFrom("Design sync");

      await user.click(screen.getByRole("button", { name: "Show the setup checklist again" }));

      expect(await screen.findByRole("heading", { level: 1, name: "Get set up" })).toBeInTheDocument();
      expect(transcriptPane()).not.toBeInTheDocument();
    });
  });

  it("logs a failed check for an active recording and shows no recording", async () => {
    const backend = fakeBackend([seedMeeting(1, "Design sync")]);
    backend.state.recording = 1;
    const failure = { kind: "internal", message: "the recorder is busy" };
    vi.mocked(invoke).mockImplementation((command, args) =>
      command === "active_recording" ? Promise.reject(failure) : backend.handle(command, args),
    );
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(logged).toHaveBeenCalledWith("couldn't read the active recording", failure));
    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");
    expect(screen.queryByRole("button", { name: "Stop recording" })).not.toBeInTheDocument();
    logged.mockRestore();
  });

  describe("stopping from the menu bar", () => {
    function stopFromMenuBar(meetingId: number) {
      emit("recording:changed", { meetingId: null });
      emit("meeting:open", { meetingId });
    }

    it("opens the stopped meeting when another meeting is showing", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");

      stopFromMenuBar(2);

      await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Retro"));
    });

    it("reads the meeting to open from the payload the core sends", async () => {
      const payload: MeetingOpen = meetingOpen;
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(payload.meetingId, "Retro")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");

      emit("recording:changed", { meetingId: null });
      emit("meeting:open", meetingOpen);

      await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Retro"));
    });

    it("leaves Settings to open the stopped meeting", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { level: 1, name: "Settings" });

      stopFromMenuBar(1);

      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");
      expect(screen.queryByRole("heading", { level: 1, name: "Settings" })).not.toBeInTheDocument();
    });

    it("leaves the selection alone when the stopped meeting is already showing", async () => {
      fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /One/ }));
      await user.keyboard("{Meta>}");
      await user.click(within(sidebar()).getByRole("button", { name: /Three/ }));
      await user.keyboard("{/Meta}");

      expect(within(sidebar()).getByText("2 meetings selected")).toBeInTheDocument();

      stopFromMenuBar(1);
      await settleBackendCalls();

      expect(within(sidebar()).getByText("2 meetings selected")).toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("One");
    });

    it("keeps your search when the stopped meeting matches it", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      const user = userEvent.setup();
      render(<App />);
      const searchBox = within(sidebar()).getByRole("searchbox", { name: "Search meetings" });
      await user.type(searchBox, "design");
      await waitFor(() => expect(within(sidebar()).queryByRole("button", { name: /Retro/ })).not.toBeInTheDocument());
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { level: 1, name: "Settings" });

      stopFromMenuBar(1);

      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");
      expect(searchBox).toHaveValue("design");
      expect(within(sidebar()).queryByRole("button", { name: /Retro/ })).not.toBeInTheDocument();
    });

    it("clears a search that hides the stopped meeting", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      const searchBox = within(sidebar()).getByRole("searchbox", { name: "Search meetings" });
      await user.type(searchBox, "retro");
      await waitFor(() =>
        expect(within(sidebar()).queryByRole("button", { name: /Design sync/ })).not.toBeInTheDocument(),
      );

      stopFromMenuBar(1);

      await waitFor(() => expect(searchBox).toHaveValue(""));
      expect(await within(sidebar()).findByRole("button", { name: /Design sync/ })).toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Design sync");
    });

    it("keeps the meeting you open while the stopped one loads", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro"), seedMeeting(3, "Standup")]);
      let release = () => {};
      const loaded = new Promise<void>((resolve) => (release = resolve));
      vi.mocked(invoke).mockImplementation(async (command, args) => {
        if (command === "get_meeting" && (args as { id: number }).id === 2) await loaded;
        return backend.handle(command, args);
      });
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Design sync");

      stopFromMenuBar(2);
      await user.click(within(sidebar()).getByRole("button", { name: /Standup/ }));
      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Standup");
      await act(async () => release());

      expect(screen.getByLabelText("Meeting title")).toHaveValue("Standup");
    });

    it("listens for the meeting to open once, however you move around", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      await user.click(within(sidebar()).getByRole("button", { name: /Retro/ }));
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { level: 1, name: "Settings" });

      expect(vi.mocked(listen).mock.calls.filter(([event]) => event === "meeting:open")).toHaveLength(1);
      expect(vi.mocked(listen).mock.calls.filter(([event]) => event === "recording:changed")).toHaveLength(1);
    });

    it("keeps the window where it is when stopping from the window", async () => {
      fakeBackend([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));
      await user.click(await screen.findByRole("button", { name: "Start recording" }));
      emit("recording:changed", { meetingId: 1 });

      await user.click(await screen.findByRole("button", { name: "Stop recording" }));
      emit("recording:changed", { meetingId: null });

      expect(screen.getByLabelText("Meeting title")).toHaveValue("Design sync");
      expect(screen.getByRole("button", { name: "Start recording" })).toBeInTheDocument();
      expect(within(sidebar()).getByRole("button", { name: /Retro/ })).toBeInTheDocument();
    });
  });

  describe("recording new meetings", () => {
    it("doesn't start recording a new meeting when the setting is off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: "New meeting" }));

      expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
      expect(backend.state.recording).toBeNull();
    });

    it("creates, opens, and records a new meeting when the setting is on", async () => {
      const backend = fakeBackend();
      backend.state.recordNewMeetings = true;
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: "New meeting" }));

      expect(await screen.findByRole("button", { name: "Stop recording" })).toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Untitled meeting");
      const item = within(sidebar()).getByRole("button", { name: /Untitled meeting/, current: "page" });
      expect(item).toHaveTextContent("Recording");
      expect(backend.state.recording).not.toBeNull();
    });

    it("starts only once, not each time you reopen the meeting", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      backend.state.recordNewMeetings = true;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await screen.findByRole("button", { name: "New meeting" }));
      await user.click(await screen.findByRole("button", { name: "Stop recording" }));
      await screen.findByRole("button", { name: "Start recording" });

      await user.click(within(sidebar()).getByRole("button", { name: /Design sync/ }));
      await user.click(within(sidebar()).getByRole("button", { name: /Untitled meeting/ }));

      expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
      expect(backend.state.recording).toBeNull();
    });

    it("keeps the new meeting open and explains why recording couldn't start", async () => {
      const backend = fakeBackend();
      backend.state.recordNewMeetings = true;
      backend.state.startError = { kind: "unavailable", message: "microphone access is off" };
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: "New meeting" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Microphone access is off.");
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Untitled meeting");
      expect(screen.getByRole("button", { name: "Start recording" })).toBeInTheDocument();
    });

    it("leaves another meeting's recording running", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      backend.state.recordNewMeetings = true;
      backend.state.recording = 1;
      const user = userEvent.setup();
      render(<App />);
      const recording = await within(sidebar()).findByRole("button", { name: /Design sync/ });
      await waitFor(() => expect(recording).toHaveTextContent("Recording"));

      await user.click(screen.getByRole("button", { name: "New meeting" }));

      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Untitled meeting");
      expect(screen.getByRole("button", { name: "Start recording" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(backend.state.recording).toBe(1);
    });
  });

  it("opens a meeting with its saved notes", async () => {
    fakeBackend([seedMeeting(1, "Design sync", "- ship dark mode")]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

    expect(await screen.findByLabelText("Meeting notes")).toHaveValue("- ship dark mode");
  });

  it("autosaves notes as you type", async () => {
    const meetings = fakeBackend([seedMeeting(1, "Standup")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Standup/ }));

    await user.type(await screen.findByLabelText("Meeting notes"), "Blocked on review");

    await waitFor(() => expect(meetings.get(1)?.notesMarkdown).toBe("Blocked on review"));
    expect(screen.getByRole("status")).toHaveTextContent("Saved");
  });

  it("saves pending notes when you switch meetings", async () => {
    const meetings = fakeBackend([seedMeeting(1, "First"), seedMeeting(2, "Second")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /First/ }));
    await user.type(await screen.findByLabelText("Meeting notes"), "quick note");

    await user.click(within(sidebar()).getByRole("button", { name: /Second/ }));

    await waitFor(() => expect(meetings.get(1)?.notesMarkdown).toBe("quick note"));
  });

  it("renames a meeting and updates the sidebar", async () => {
    fakeBackend([seedMeeting(1, "Untitled meeting")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Untitled meeting/ }));

    const title = await screen.findByLabelText("Meeting title");
    await user.clear(title);
    await user.type(title, "Quarterly planning{Enter}");

    expect(await within(sidebar()).findByRole("button", { name: /Quarterly planning/ })).toBeInTheDocument();
  });

  it("deletes a meeting only after confirmation", async () => {
    const meetings = fakeBackend([seedMeeting(1, "Old sync")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Old sync/ }));

    await user.click(await screen.findByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(meetings.has(1)).toBe(true);

    await user.click(screen.getByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Delete meeting" }));

    await waitFor(() => expect(meetings.has(1)).toBe(false));
    expect(within(sidebar()).queryByRole("button", { name: /Old sync/ })).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Start your first meeting" })).toBeInTheDocument();
  });

  it("shows an error with a retry when meetings fail to load", async () => {
    const backend = fakeBackend([seedMeeting(1, "Recovered")]);
    let failed = false;
    vi.mocked(invoke).mockImplementation((command, args) => {
      if (command !== "list_meetings" || failed) return backend.handle(command, args);
      failed = true;
      return Promise.reject({ kind: "internal", message: "disk I/O error" });
    });
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(await within(sidebar()).findByRole("button", { name: /Recovered/ })).toBeInTheDocument();
  });

  describe("search", () => {
    function searchBox() {
      return within(sidebar()).getByRole("searchbox", { name: "Search meetings" });
    }

    it("finds meetings by title, notes, or transcript", async () => {
      fakeBackend(
        [seedMeeting(1, "Budget review"), seedMeeting(2, "Planning", "- move the budget"), seedMeeting(3, "Standup"), seedMeeting(4, "Retro")],
        [segment(1, 3, "them", 0, "The budget is final.")],
      );
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Retro/ });

      await user.type(searchBox(), "budg");

      await waitFor(() => expect(within(sidebar()).queryByRole("button", { name: /Retro/ })).not.toBeInTheDocument());
      for (const title of ["Budget review", "Planning", "Standup"]) {
        expect(within(sidebar()).getByRole("button", { name: new RegExp(title) })).toBeInTheDocument();
      }
    });

    it("waits for typing to pause before searching", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Design sync/ });

      await user.type(searchBox(), "design");

      await waitFor(() => expect(backend.state.queries).toContain("design"));
      expect(backend.state.queries).toEqual([null, "design"]);
    });

    it("says when nothing matches, and clears with Escape", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Design sync/ });

      await user.type(searchBox(), "zebra");

      expect(await within(sidebar()).findByText("No meetings match “zebra”.")).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Pick a meeting" })).toBeInTheDocument();

      await user.keyboard("{Escape}");

      expect(searchBox()).toHaveValue("");
      expect(await within(sidebar()).findByRole("button", { name: /Design sync/ })).toBeInTheDocument();
    });

    it("pages through search results", async () => {
      const backend = fakeBackend([
        ...Array.from({ length: 55 }, (_, i) => seedMeeting(i + 1, `Sync ${i + 1}`)),
        seedMeeting(100, "Other"),
      ]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /^Sync 1,/ });

      await user.type(searchBox(), "sync");
      await waitFor(() => expect(backend.state.queries).toContain("sync"));
      await user.click(await within(sidebar()).findByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("button", { name: /^Sync 55,/ })).toBeInTheDocument();
      expect(within(sidebar()).queryByRole("button", { name: /Other/ })).not.toBeInTheDocument();
      expect(backend.state.queries[backend.state.queries.length - 1]).toBe("sync");
    });

    it("clears the search when you create a meeting", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Design sync/ });
      await user.type(searchBox(), "zebra");
      await within(sidebar()).findByText("No meetings match “zebra”.");

      await user.click(screen.getByRole("button", { name: "New meeting" }));

      expect(searchBox()).toHaveValue("");
      expect(await within(sidebar()).findByRole("button", { name: /Untitled meeting/, current: "page" })).toBeInTheDocument();
      expect(await within(sidebar()).findByRole("button", { name: /Design sync/ })).toBeInTheDocument();
    });
  });

  describe("paging", () => {
    const many = () => Array.from({ length: 60 }, (_, i) => seedMeeting(i + 1, `Meeting ${i + 1}`));
    const listed = () => within(sidebar()).queryAllByRole("button", { name: /^Meeting \d+,/ });

    it("loads the newest page first and the rest on request", async () => {
      fakeBackend(many());
      const user = userEvent.setup();
      render(<App />);

      expect(await within(sidebar()).findByRole("button", { name: /^Meeting 1,/ })).toBeInTheDocument();
      expect(listed()).toHaveLength(50);
      expect(within(sidebar()).queryByRole("button", { name: /^Meeting 51,/ })).not.toBeInTheDocument();

      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("button", { name: /^Meeting 60,/ })).toBeInTheDocument();
      expect(listed()).toHaveLength(60);
      expect(within(sidebar()).queryByRole("button", { name: "Show more meetings" })).not.toBeInTheDocument();
    });

    it("doesn't offer more when every meeting fits on one page", async () => {
      fakeBackend([seedMeeting(1, "Only one")]);
      render(<App />);

      expect(await within(sidebar()).findByRole("button", { name: /Only one/ })).toBeInTheDocument();
      expect(within(sidebar()).queryByRole("button", { name: "Show more meetings" })).not.toBeInTheDocument();
    });

    it("keeps the loaded meetings and offers a retry when the next page fails", async () => {
      const backend = fakeBackend(many());
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /^Meeting 1,/ });
      backend.state.listError = { kind: "internal", message: "disk I/O error" };

      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("alert")).toHaveTextContent(
        "Couldn't load more meetings. The app couldn't read or write your meetings.",
      );
      expect(listed()).toHaveLength(50);

      backend.state.listError = null;
      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("button", { name: /^Meeting 60,/ })).toBeInTheDocument();
      expect(within(sidebar()).queryByRole("alert")).not.toBeInTheDocument();
    });

    it("keeps a new meeting at the top while paging", async () => {
      fakeBackend(many());
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /^Meeting 1,/ });

      await user.click(screen.getByRole("button", { name: "New meeting" }));
      await screen.findByLabelText("Meeting title");
      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      await within(sidebar()).findByRole("button", { name: /^Meeting 60,/ });
      const titles = within(sidebar())
        .getAllByRole("button", { name: /^(Meeting \d+|Untitled meeting),/ })
        .map((item) => item.querySelector(".meeting-title")?.textContent);
      expect(titles[0]).toBe("Untitled meeting");
      expect(titles).toHaveLength(61);
      expect(new Set(titles).size).toBe(61);
    });
  });

  it("explains when an opened meeting no longer exists", async () => {
    const meetings = fakeBackend([seedMeeting(1, "Vanishing")]);
    const user = userEvent.setup();
    render(<App />);
    const item = await within(sidebar()).findByRole("button", { name: /Vanishing/ });
    meetings.delete(1);

    await user.click(item);

    expect(await screen.findByRole("alert")).toHaveTextContent("That meeting no longer exists.");
  });

  it("starts and stops recording, and marks the meeting in the sidebar", async () => {
    const backend = fakeBackend([seedMeeting(1, "Design sync")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

    await user.click(await screen.findByRole("button", { name: "Start recording" }));

    expect(await screen.findByRole("button", { name: "Stop recording" })).toBeInTheDocument();
    expect(within(sidebar()).getByRole("button", { name: /Design sync/ })).toHaveTextContent("Recording");
    expect(backend.state.recording).toBe(1);

    await user.click(screen.getByRole("button", { name: "Stop recording" }));

    expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
    expect(backend.state.recording).toBeNull();
  });

  it("explains why recording couldn't start", async () => {
    const backend = fakeBackend([seedMeeting(1, "Design sync")]);
    backend.state.startError = { kind: "unavailable", message: "no microphone is available" };
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

    await user.click(await screen.findByRole("button", { name: "Start recording" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("No microphone is available.");
    expect(screen.getByRole("button", { name: "Start recording" })).toBeInTheDocument();
  });

  it("shows the saved transcript with speakers and times", async () => {
    fakeBackend(
      [seedMeeting(1, "Design sync")],
      [segment(2, 1, "them", 65_000, "Agreed, ship it."), segment(1, 1, "me", 3_000, "Let's lock the copy.")],
    );
    const user = userEvent.setup();
    render(<App />);

    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    const items = await within(transcript).findAllByRole("listitem");
    expect(items.map((item) => item.textContent)).toEqual([
      `${speakerLabels.me} 0:03Let's lock the copy.`,
      `${speakerLabels.them} 1:05Agreed, ship it.`,
    ]);
  });

  it("names the participant who spoke when the core knows the name", async () => {
    fakeBackend(
      [seedMeeting(1, "Design sync")],
      [
        segment(1, 1, "them", 3_000, "Ship it Friday.", "Ava Stone"),
        segment(2, 1, "them", 9_000, "Sounds good.", null),
        segment(3, 1, "me", 12_000, "Agreed.", "Ava Stone"),
      ],
    );
    const user = userEvent.setup();
    render(<App />);

    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    const items = await within(transcript).findAllByRole("listitem");
    expect(items.map((item) => item.textContent)).toEqual([
      "Ava Stone 0:03Ship it Friday.",
      `${speakerLabels.them} 0:09Sounds good.`,
      `${speakerLabels.me} 0:12Agreed.`,
    ]);
  });

  describe("speaker colors", () => {
    const named = () => [
      segment(1, 1, "them", 1_000, "Ship it Friday.", "Ava Stone"),
      segment(2, 1, "them", 2_000, "Friday works.", "Ben Ito"),
      segment(3, 1, "them", 3_000, "Sounds good.", null),
      segment(4, 1, "me", 4_000, "Agreed.", null),
      segment(5, 1, "them", 5_000, "Then it's set.", "Ava Stone"),
    ];

    async function openTranscript(title: string) {
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: new RegExp(title) }));
      return { user, transcript: screen.getByRole("complementary", { name: "Transcript" }) };
    }

    function labels(transcript: HTMLElement) {
      return within(transcript)
        .getAllByRole("listitem")
        .map((item) => {
          const label = item.querySelector(".speaker")!;
          const color = [...label.classList].find((name) => name.startsWith("speaker-color-")) ?? null;
          return [label.textContent, color];
        });
    }

    it("gives each named speaker a color with their name when color coding is on", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")], named());
      backend.state.colorSpeakers = true;
      const { transcript } = await openTranscript("Design sync");
      await within(transcript).findByText("Then it's set.");

      expect(labels(transcript)).toEqual([
        ["Ava Stone 0:01", "speaker-color-1"],
        ["Ben Ito 0:02", "speaker-color-2"],
        [`${speakerLabels.them} 0:03`, null],
        [`${speakerLabels.me} 0:04`, null],
        ["Ava Stone 0:05", "speaker-color-1"],
      ]);
    });

    it("keeps the labels as before when color coding is off", async () => {
      fakeBackend([seedMeeting(1, "Design sync")], named());
      const { transcript } = await openTranscript("Design sync");
      await within(transcript).findByText("Then it's set.");

      expect(labels(transcript).map(([, color]) => color)).toEqual([null, null, null, null, null]);
    });

    it("keeps each color while lines arrive late and are removed during a recording", async () => {
      const backend = fakeBackend([seedMeeting(1, "Open")]);
      backend.state.colorSpeakers = true;
      const { user, transcript } = await openTranscript("Open");
      await user.click(await screen.findByRole("button", { name: "Start recording" }));
      await within(transcript).findByText(/Listening/);

      emit("transcript:segment", segment(10, 1, "them", 5_000, "First.", "Ava Stone"));
      emit("transcript:segment", segment(11, 1, "them", 9_000, "Second.", "Ben Ito"));
      await within(transcript).findByText("Second.");
      emit("transcript:segment", segment(12, 1, "them", 1_000, "Late.", "Cara Diaz"));
      await within(transcript).findByText("Late.");
      emit("transcript:removed", { meetingId: 1, ids: [10] });
      await waitFor(() => expect(within(transcript).queryByText("First.")).not.toBeInTheDocument());
      emit("transcript:segment", segment(13, 1, "them", 12_000, "Fourth.", "Dan Wu"));
      await within(transcript).findByText("Fourth.");

      expect(labels(transcript)).toEqual([
        ["Cara Diaz 0:01", "speaker-color-3"],
        ["Ben Ito 0:09", "speaker-color-2"],
        ["Dan Wu 0:12", "speaker-color-4"],
      ]);
    });
  });

  it("adds live segments for the open meeting only", async () => {
    fakeBackend([seedMeeting(1, "Open"), seedMeeting(2, "Other")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    await within(transcript).findByText(/Listening/);

    emit("transcript:segment", segment(10, 2, "me", 0, "Not for this meeting"));
    emit("transcript:segment", segment(11, 1, "me", 1000, "Hello everyone"));

    expect(await within(transcript).findByText("Hello everyone")).toBeInTheDocument();
    expect(within(transcript).queryByText("Not for this meeting")).not.toBeInTheDocument();
  });

  it("removes an echo line it already showed", async () => {
    fakeBackend([seedMeeting(1, "Open")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    await within(transcript).findByText(/Listening/);

    emit("transcript:segment", segment(20, 1, "me", 1300, "I'll send the strings tonight"));
    emit("transcript:segment", segment(21, 1, "them", 1000, "I'll send the strings tonight."));
    expect(await within(transcript).findByText("I'll send the strings tonight")).toBeInTheDocument();
    emit("transcript:removed", { meetingId: 2, ids: [21] });
    emit("transcript:removed", { meetingId: 1, ids: [20] });

    await waitFor(() => expect(within(transcript).queryByText("I'll send the strings tonight")).not.toBeInTheDocument());
    expect(within(transcript).getByText("I'll send the strings tonight.")).toBeInTheDocument();
  });

  it("replaces a line it already showed when it arrives again without echo", async () => {
    fakeBackend([seedMeeting(1, "Open")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    await within(transcript).findByText(/Listening/);

    emit("transcript:segment", segment(30, 1, "me", 1300, "we moved the invoices yesterday, okay, send the totals"));
    expect(await within(transcript).findByText(/we moved the invoices/)).toBeInTheDocument();
    emit("transcript:segment", segment(30, 1, "me", 1300, "okay, send the totals"));

    expect(await within(transcript).findByText("okay, send the totals")).toBeInTheDocument();
    expect(within(transcript).queryByText(/we moved the invoices/)).not.toBeInTheDocument();
  });

  it("shows what each side is saying until its segment replaces it", async () => {
    fakeBackend([seedMeeting(1, "Open"), seedMeeting(2, "Other")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    await within(transcript).findByText(/Listening/);

    emit("transcript:preview", { meetingId: 2, source: "them", startMs: 0, text: "Not for this meeting" });
    emit("transcript:preview", { meetingId: 1, source: "them", startMs: 4000, text: "We moved the" });
    emit("transcript:preview", { meetingId: 1, source: "them", startMs: 4000, text: "We moved the invoices" });
    emit("transcript:preview", { meetingId: 1, source: "me", startMs: 2000, text: "Sounds" });

    const items = await within(transcript).findAllByRole("listitem");
    expect(items.map((item) => item.textContent)).toEqual([
      "Me 0:02Sounds (still listening)",
      "Meeting Participants 0:04We moved the invoices (still listening)",
    ]);
    expect(items[1]).toHaveClass("is-tentative");
    expect(nth(items, 1).closest("[aria-live]")).toBeNull();
    expect(within(transcript).queryByText(/Listening/)).not.toBeInTheDocument();
    expect(within(transcript).queryByText(/Not for this meeting/)).not.toBeInTheDocument();

    emit("transcript:segment", segment(40, 1, "them", 4000, "We moved the invoices yesterday."));
    emit("transcript:preview", { meetingId: 1, source: "them", startMs: 4000, text: "" });

    await waitFor(() => expect(within(transcript).queryByText(/We moved the invoices \(/)).not.toBeInTheDocument());
    const final = within(transcript).getByText("We moved the invoices yesterday.").closest("li");
    expect(final).not.toHaveClass("is-tentative");
    expect(final?.closest("[aria-live]")).not.toBeNull();
    expect(within(transcript).getByText(/Sounds/)).toBeInTheDocument();
  });

  it("keeps the last words shown after stopping until their segment arrives", async () => {
    fakeBackend([seedMeeting(1, "Open")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    const transcript = screen.getByRole("complementary", { name: "Transcript" });
    emit("transcript:preview", { meetingId: 1, source: "me", startMs: 1000, text: "That's all from" });
    await within(transcript).findByText(/That's all from/);

    await user.click(screen.getByRole("button", { name: "Stop recording" }));
    expect(within(transcript).getByText(/That's all from/)).toBeInTheDocument();
    emit("transcript:segment", segment(50, 1, "me", 1000, "That's all from me."));
    emit("transcript:preview", { meetingId: 1, source: "me", startMs: 1000, text: "" });

    await waitFor(() => expect(within(transcript).queryByText(/That's all from \(/)).not.toBeInTheDocument());
    expect(within(transcript).getByText("That's all from me.")).toBeInTheDocument();
  });

  it("shows transcript empty states", async () => {
    fakeBackend([seedMeeting(1, "Quiet")]);
    const user = userEvent.setup();
    render(<App />);
    const transcript = screen.getByRole("complementary", { name: "Transcript" });

    expect(within(transcript).getByText("Open a meeting to see its transcript.")).toBeInTheDocument();
    await user.click(await within(sidebar()).findByRole("button", { name: /Quiet/ }));

    expect(await within(transcript).findByText(/Start recording to transcribe/)).toBeInTheDocument();
  });

  describe("transcript scrolling", () => {
    const pane = () => screen.getByRole("complementary", { name: "Transcript" }) as HTMLElement;

    function scrollPane(position: "bottom" | "top") {
      const metrics =
        position === "bottom"
          ? { scrollTop: 2000, scrollHeight: 2300, clientHeight: 300 }
          : { scrollTop: 0, scrollHeight: 2300, clientHeight: 300 };
      Object.defineProperties(
        pane(),
        Object.fromEntries(Object.entries(metrics).map(([name, value]) => [name, { value, configurable: true }])),
      );
      fireEvent.scroll(pane());
    }

    async function startRecording() {
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
      await user.click(await screen.findByRole("button", { name: "Start recording" }));
      await screen.findByRole("button", { name: "Stop recording" });
      return user;
    }

    const scrollCalls = () => vi.mocked(HTMLElement.prototype.scrollIntoView).mock.calls;

    beforeEach(() => {
      HTMLElement.prototype.scrollIntoView = vi.fn();
    });

    afterEach(() => {
      delete (HTMLElement.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    });

    it("keeps the latest text in view while the pane is at the bottom", async () => {
      fakeBackend([seedMeeting(1, "Open")]);
      await startRecording();
      scrollPane("bottom");
      vi.mocked(HTMLElement.prototype.scrollIntoView).mockClear();

      emit("transcript:segment", segment(10, 1, "me", 1000, "Hello everyone"));
      emit("transcript:preview", { meetingId: 1, source: "them", startMs: 2000, text: "We're" });

      expect(await within(pane()).findByText("Hello everyone")).toBeInTheDocument();
      expect(scrollCalls()).toEqual([[{ block: "end" }], [{ block: "end" }]]);
    });

    it("stops following after the user scrolls up, and offers to jump back", async () => {
      fakeBackend([seedMeeting(1, "Open")]);
      await startRecording();
      scrollPane("bottom");
      scrollPane("top");

      expect(screen.getByRole("button", { name: "Jump to latest" })).toBeInTheDocument();
      vi.mocked(HTMLElement.prototype.scrollIntoView).mockClear();

      emit("transcript:segment", segment(10, 1, "me", 1000, "Hello everyone"));
      emit("transcript:preview", { meetingId: 1, source: "them", startMs: 2000, text: "We're" });

      expect(await within(pane()).findByText("Hello everyone")).toBeInTheDocument();
      expect(scrollCalls()).toEqual([]);
      expect(pane().scrollTop).toBe(0);
      expect(screen.getByRole("button", { name: "Jump to latest" })).toBeInTheDocument();
    });

    it("resumes following when the user scrolls back to the bottom", async () => {
      fakeBackend([seedMeeting(1, "Open")]);
      await startRecording();
      scrollPane("top");
      expect(screen.getByRole("button", { name: "Jump to latest" })).toBeInTheDocument();
      vi.mocked(HTMLElement.prototype.scrollIntoView).mockClear();

      scrollPane("bottom");

      expect(screen.queryByRole("button", { name: "Jump to latest" })).not.toBeInTheDocument();
      expect(scrollCalls()).toEqual([[{ block: "end" }]]);
    });

    it("jumps to the latest text from the control", async () => {
      fakeBackend([seedMeeting(1, "Open")]);
      const user = await startRecording();
      scrollPane("top");
      vi.mocked(HTMLElement.prototype.scrollIntoView).mockClear();

      await user.click(screen.getByRole("button", { name: "Jump to latest" }));

      expect(screen.queryByRole("button", { name: "Jump to latest" })).not.toBeInTheDocument();
      expect(scrollCalls()).toEqual([[{ block: "end" }]]);
    });

    it("keeps the pane where a citation jumped it", async () => {
      fakeBackend(
        [seedMeeting(1, "Open")],
        [
          segment(1, 1, "me", 0, "Let's start with the copy."),
          segment(2, 1, "them", 5000, "I have one more pass on it."),
          segment(3, 1, "me", 10000, "Thursday works for me."),
        ],
      );
      await startRecording();
      scrollPane("bottom");
      vi.mocked(HTMLElement.prototype.scrollIntoView).mockClear();

      expect(showSegment(1, 0)).toBe(true);
      expect(scrollCalls()).toEqual([[{ block: "center" }]]);

      scrollPane("top");
      vi.mocked(HTMLElement.prototype.scrollIntoView).mockClear();

      emit("transcript:segment", segment(4, 1, "them", 15000, "Thanks, ship it."));
      await within(pane()).findByText("Thanks, ship it.");

      expect(scrollCalls()).toEqual([]);
      expect(screen.getByRole("button", { name: "Jump to latest" })).toBeInTheDocument();
    });

    it("doesn't offer the jump control when not recording", async () => {
      fakeBackend([seedMeeting(1, "Open")], [segment(1, 1, "me", 0, "Let's start with the copy.")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Open/ }));
      await within(pane()).findByText("Let's start with the copy.");

      scrollPane("top");

      expect(screen.queryByRole("button", { name: "Jump to latest" })).not.toBeInTheDocument();
    });
  });

  it("restores the recording state when the window reloads", async () => {
    const backend = fakeBackend([seedMeeting(1, "Still going")]);
    backend.state.recording = 1;
    const user = userEvent.setup();
    render(<App />);

    await user.click(await within(sidebar()).findByRole("button", { name: /Still going/ }));

    expect(await screen.findByRole("button", { name: "Stop recording" })).toBeInTheDocument();
  });

  it("won't delete a meeting that is recording", async () => {
    const backend = fakeBackend([seedMeeting(1, "Live")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Live/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    await screen.findByRole("button", { name: "Stop recording" });

    await user.click(screen.getByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Delete meeting" }));

    expect(await screen.findByText("Stop recording before deleting this meeting.")).toBeInTheDocument();
    expect(backend.has(1)).toBe(true);
  });

  it("names both sources while recording", async () => {
    fakeBackend([seedMeeting(1, "Call")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));

    await user.click(await screen.findByRole("button", { name: "Start recording" }));

    expect(await screen.findByText("Recording your microphone and system audio")).toBeInTheDocument();
  });

  it("keeps recording and explains when one source is unavailable", async () => {
    const backend = fakeBackend([seedMeeting(1, "Call")]);
    backend.state.unavailable = [{ source: "them", message: "system audio couldn't start: tap failed" }];
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));

    await user.click(await screen.findByRole("button", { name: "Start recording" }));

    expect(await screen.findByText("Recording your microphone")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("System audio couldn't start: tap failed.");
  });

  it("opens a meeting the menu bar started recording", async () => {
    const backend = fakeBackend([seedMeeting(1, "Design sync")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

    const meeting = (await backend.handle("create_meeting", { title: "" })) as { id: number };
    backend.state.recording = meeting.id;
    emit("recording:changed", { meetingId: meeting.id });

    await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Untitled meeting"));
    expect(within(sidebar()).getByRole("button", { name: /Untitled meeting/, current: "page" })).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Stop recording" })).toBeInTheDocument();
  });

  it("shows a recording stopped from the menu bar", async () => {
    const backend = fakeBackend([seedMeeting(1, "Call")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    await screen.findByRole("button", { name: "Stop recording" });

    backend.state.recording = null;
    emit("recording:changed", { meetingId: null });

    expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
    expect(screen.getByLabelText("Meeting title")).toHaveValue("Call");
  });

  it("shows a problem reported during the recording", async () => {
    fakeBackend([seedMeeting(1, "Call")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    await screen.findByRole("button", { name: "Stop recording" });

    emit("recording:issue", { meetingId: 2, source: "me", message: "not this meeting" });
    emit("recording:issue", { meetingId: 1, source: "me", message: "the microphone stopped: device unplugged" });

    expect(await screen.findByRole("alert")).toHaveTextContent("The microphone stopped: device unplugged.");
    expect(screen.getByText("Recording system audio")).toBeInTheDocument();
    expect(screen.queryByText(/not this meeting/i)).not.toBeInTheDocument();
  });

  it("hints at the system audio permission until the other side is heard", async () => {
    const backend = fakeBackend([seedMeeting(1, "Call")]);
    backend.state.systemAudioPermission = null;
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    const transcript = screen.getByRole("complementary", { name: "Transcript" });

    expect(await within(transcript).findByText(/Allow Earshot Notes in System Settings/)).toBeInTheDocument();
    emit("transcript:segment", segment(5, 1, "them", 1000, "Can you hear me?"));

    await waitFor(() => expect(within(transcript).queryByText(/Not seeing the other side/)).not.toBeInTheDocument());
  });

  it("suggests headphones before recording starts", async () => {
    fakeBackend([seedMeeting(1, "Call")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));

    expect(await screen.findByText(/Use headphones for the best transcript/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start recording" }));

    await screen.findByRole("button", { name: "Stop recording" });
    expect(screen.queryByText(/Use headphones/)).not.toBeInTheDocument();
  });

  it("reminds you about recording consent before recording starts", async () => {
    fakeBackend([seedMeeting(1, "Call")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));

    expect(await screen.findByText(CONSENT_NOTICE)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start recording" }));

    await screen.findByRole("button", { name: "Stop recording" });
    expect(screen.queryByText(CONSENT_NOTICE)).not.toBeInTheDocument();
  });

  describe("summaries", () => {
    const summaryTab = () => within(screen.getByRole("tabpanel", { name: "Summary" }));

    async function openMeeting(title: string) {
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: new RegExp(title) }));
      await screen.findByRole("tab", { name: "My notes" });
      return user;
    }

    it("explains how to add a model and imports one", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();
      await user.click(await screen.findByRole("button", { name: "Import model file" }));

      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
      expect(backend.state.model?.filePath).toBe("/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf");
    });

    it("leaves things unchanged when the file picker is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.pick = null;
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      await user.click(await screen.findByRole("button", { name: "Import model file" }));

      await waitFor(() => expect(screen.getByRole("button", { name: "Import model file" })).toBeEnabled());
      expect(backend.state.dialogs).toEqual(["model file"]);
      expect(backend.state.model).toBeNull();
      expect(screen.getByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("explains a file that isn't a model", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.importError = { kind: "invalid", message: "that file isn't a GGUF model" };
      backend.state.pick = "/tmp/notes.gguf";
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      await user.click(await screen.findByRole("button", { name: "Import model file" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("That file isn't a GGUF model.");
    });

    it("streams a summary and then shows the saved notes", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("button", { name: "Summarize" }));

      expect(screen.getByRole("tab", { name: "Summary" })).toHaveAttribute("aria-selected", "true");
      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
      emit("summary:progress", { meetingId: 1, stage: "reading", part: 1, parts: 3 });
      expect(screen.getByText("Reading the transcript, part 1 of 3…")).toBeInTheDocument();
      emit("summary:progress", { meetingId: 1, stage: "writing" });
      emit("summary:text", { meetingId: 1, text: "## Decisions\n- Ship " });
      emit("summary:text", { meetingId: 1, text: "Friday" });
      expect(screen.getByRole("heading", { name: "Decisions" })).toBeInTheDocument();
      expect(screen.getByText("Ship Friday")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarizing…" })).toBeDisabled();

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "## Decisions\n- Ship Friday") });

      expect(await screen.findByText("Summary of the whole meeting")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
    });

    it("shows the title a summary gives an untitled meeting", async () => {
      const backend = fakeBackend([seedMeeting(1, "Untitled meeting")]);
      backend.state.model = testModel();
      const user = await openMeeting("Untitled meeting");
      await user.click(screen.getByRole("button", { name: "Summarize" }));

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "- Cut travel"), title: "Budget review" });

      await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Budget review"));
      expect(within(sidebar()).getByRole("button", { name: /Budget review/ })).toBeInTheDocument();
    });

    it("names a meeting in the sidebar while another meeting is open", async () => {
      fakeBackend([seedMeeting(1, "Untitled meeting"), seedMeeting(2, "Standup")]);
      await openMeeting("Standup");

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "- Cut travel"), title: "Budget review" });

      expect(await within(sidebar()).findByRole("button", { name: /Budget review/ })).toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Standup");
    });

    it("keeps a title you're typing when a summary names the meeting", async () => {
      const backend = fakeBackend([seedMeeting(1, "Untitled meeting")]);
      const user = await openMeeting("Untitled meeting");
      const field = screen.getByLabelText("Meeting title");
      await user.clear(field);
      await user.type(field, "Mine");

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "- Cut travel"), title: "Budget review" });
      await within(sidebar()).findByRole("button", { name: /Budget review/ });
      expect(field).toHaveValue("Mine");
      await user.tab();

      expect(await within(sidebar()).findByRole("button", { name: /Mine/ })).toBeInTheDocument();
      expect(backend.get(1)?.title).toBe("Mine");
    });

    it("labels the button and the result as partial while recording", async () => {
      const backend = fakeBackend([seedMeeting(1, "Live")]);
      backend.state.model = testModel();
      backend.state.recording = 1;
      backend.state.summaries.set(1, savedSummary(1, "- so far", false));
      const user = await openMeeting("Live");

      expect(screen.getByRole("button", { name: "Summarize so far" })).toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await screen.findByText("Partial summary, up to 12:34 into the meeting")).toBeInTheDocument();
    });

    it("cancels a running summary", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("button", { name: "Summarize" }));

      await user.click(await screen.findByRole("button", { name: "Cancel" }));
      emit("summary:failed", { meetingId: 1, message: "the summary was cancelled", cancelled: true });

      expect(backend.state.cancelled).toBe(true);
      expect(await screen.findByText("Summary cancelled.")).toBeInTheDocument();
    });

    it("shows why a summary couldn't start", async () => {
      const backend = fakeBackend([seedMeeting(1, "Empty")]);
      backend.state.model = testModel();
      backend.state.summarizeError = {
        kind: "conflict",
        message: "there's nothing to summarize yet. Record the meeting or write some notes first",
      };
      const user = await openMeeting("Empty");

      await user.click(screen.getByRole("button", { name: "Summarize" }));

      expect(await screen.findByText(/There's nothing to summarize yet/)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
    });

    it("keeps unsaved notes when switching tabs", async () => {
      fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");

      await user.type(screen.getByLabelText("Meeting notes"), "draft idea");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      await user.click(screen.getByRole("tab", { name: "My notes" }));

      expect(screen.getByLabelText("Meeting notes")).toHaveValue("draft idea");
    });

    it("shows a summary that started when the recording stopped", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();

      emit("summary:progress", { meetingId: 1, stage: "loading" });

      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarizing…" })).toBeDisabled();
      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "## Decisions\n- Ship Friday") });
      expect(await screen.findByText("Summary of the whole meeting")).toBeInTheDocument();
    });

    it("switches to the summary when one starts after the recording stops", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Chat" }));

      emit("summary:progress", { meetingId: 1, stage: "loading" });

      expect(await screen.findByRole("tab", { name: "Summary", selected: true })).toBeInTheDocument();
      expect(screen.getByText("Loading the model…")).toBeVisible();
    });

    it("switches to the summary to explain there's nothing to summarize after the recording stops", async () => {
      const backend = fakeBackend([seedMeeting(1, "Empty")]);
      backend.state.model = testModel();
      await openMeeting("Empty");

      emit("summary:failed", {
        meetingId: 1,
        message: "there's nothing to summarize yet. Record the meeting or write some notes first",
        cancelled: false,
      });

      expect(await screen.findByRole("tab", { name: "Summary", selected: true })).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent("Couldn't write the summary: there's nothing to summarize yet.");
    });

    it("stays on your notes when another meeting's summary starts or fails", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync"), seedMeeting(2, "Other")]);
      backend.state.model = testModel();
      await openMeeting("Sync");

      emit("summary:progress", { meetingId: 2, stage: "loading" });
      emit("summary:failed", { meetingId: 2, message: "the model couldn't load", cancelled: false });

      await waitFor(() => expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled());
      expect(screen.getByRole("tab", { name: "My notes", selected: true })).toBeInTheDocument();
    });

    it("explains why a summary started when the recording stopped failed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Empty")]);
      backend.state.model = testModel();
      const user = await openMeeting("Empty");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      await screen.findByText(/No summary yet/);

      emit("summary:failed", {
        meetingId: 1,
        message: "there's nothing to summarize yet. Record the meeting or write some notes first",
        cancelled: false,
      });

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "Couldn't write the summary: there's nothing to summarize yet.",
      );
      expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
    });

    it("resumes showing a summary that was already running", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      backend.state.summarizing = 1;
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
    });

    it("downloads the recommended model with progress", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await summaryTab().findByText("Recommended")).toBeInTheDocument();
      await user.click(within(screen.getByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }));

      expect(backend.state.downloading).toBe(true);
      emit("model:download-progress", {
        modelId: "qwen3.5-4b-q4_k_m",
        phase: "downloading",
        received: 1_370_468_944,
        total: 2_740_937_888,
      });
      expect(screen.getByRole("status")).toHaveTextContent("1.4 GB of 2.7 GB (50%)");
      expect(screen.getByRole("progressbar", { name: "Downloading Qwen3.5 4B" })).toHaveAttribute("value", "1370468944");
      emit("model:download-progress", { modelId: "qwen3.5-4b-q4_k_m", phase: "verifying" });
      expect(summaryTab().getByText("Verifying the download…")).toBeInTheDocument();

      emit("model:download-done", { model: testModel() });

      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
    });

    it("lists every model with a description and recommends only Qwen3.5 4B", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await summaryTab().findByText("The most detailed summaries. Slower, and uses more memory.")).toBeInTheDocument();
      expect(summaryTab().getByText("Fast and light, with detailed summaries. A good fit for most meetings.")).toBeInTheDocument();
      expect(summaryTab().getAllByText("Recommended")).toHaveLength(1);
      const qwen = screen.getByRole("group", { name: "Qwen3.5 9B" });

      await user.click(within(qwen).getByRole("button", { name: "Download (5.7 GB)" }));

      expect(backend.state.downloadedId).toBe("qwen3.5-9b-q4_k_m");
    });

    it("shows where each model comes from and opens its Hugging Face page", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      const qwen = await screen.findByRole("group", { name: "Qwen3.5 9B" });
      expect(qwen).toHaveTextContent("unsloth/Qwen3.5-9B-GGUF - Q4_K_M - 99a1b21");
      await user.click(within(qwen).getByRole("button", { name: "unsloth/Qwen3.5-9B-GGUF" }));

      expect(backend.state.openedModelPage).toBe("qwen3.5-9b-q4_k_m");
    });

    it("explains when a model's page can't be opened", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.openModelPageError = { kind: "unavailable", message: "couldn't open the model's Hugging Face page" };
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      await user.click(await screen.findByRole("button", { name: "unsloth/Qwen3.5-4B-GGUF" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't open the model's Hugging Face page");
    });

    it("offers to resume a partial download", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.partialBytes = 1_200_000_000;
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await screen.findByRole("button", { name: "Resume download (1.2 of 2.7 GB)" })).toBeInTheDocument();
    });

    it("cancels a download and explains a failed one", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      await user.click(within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }));

      await user.click(await screen.findByRole("button", { name: "Cancel" }));
      expect(backend.state.downloadCancelled).toBe(true);
      backend.state.downloading = false;
      backend.state.partialBytes = 400_000_000;
      emit("model:download-failed", { modelId: "qwen3.5-4b-q4_k_m", message: "the download was cancelled", cancelled: true });
      expect(await screen.findByRole("button", { name: "Resume download (0.4 of 2.7 GB)" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();

      emit("model:download-failed", {
        modelId: "qwen3.5-4b-q4_k_m",
        message: "there isn't enough free disk space for this model",
        cancelled: false,
      });
      expect(await screen.findByRole("alert")).toHaveTextContent("There isn't enough free disk space for this model.");
    });

    it("picks up a download already in progress", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.downloading = true;
      backend.state.partialBytes = 274_093_789;
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await summaryTab().findByText(/0.3 GB of 2.7 GB \(10%\)/)).toBeInTheDocument();
    });
  });

  describe("chat", () => {
    const LAUNCH_SOURCES = [
      { kind: "transcript" as const, label: "S1", segmentId: 7, startMs: 65_000 },
      { kind: "notes" as const, label: "N1", text: "- Launch: May 4" },
    ];

    async function openChat(notes = "- Launch: May 4\n- Hiring: two roles", withModel = true) {
      const backend = fakeBackend(
        [seedMeeting(1, "Sync", notes)],
        [segment(7, 1, "them", 65_000, "The launch moves to May 4.")],
      );
      if (withModel) backend.state.model = testModel();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await user.click(await screen.findByRole("tab", { name: "Chat" }));
      return { backend, user };
    }

    it("asks a question, streams the answer, and shows it with its sources", async () => {
      const { backend, user } = await openChat();
      expect(await screen.findByText(/Ask a question about this meeting/)).toBeInTheDocument();

      await user.type(screen.getByLabelText("Ask about this meeting"), "When is the launch?{Enter}");

      expect(backend.state.asked).toEqual([{ meetingId: 1, question: "When is the launch?" }]);
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("");
      expect(screen.getByText("Loading the model…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Ask" })).toBeDisabled();
      emit("chat:progress", { meetingId: 1, stage: "writing" });
      emit("chat:text", { meetingId: 1, text: "It moves to May 4 [S1" });
      emit("chat:text", { meetingId: 1, text: "]." });
      expect(screen.getByText("Writing an answer…")).toBeInTheDocument();
      expect(screen.getByText("It moves to May 4.")).toBeInTheDocument();

      const [question, answer] = chatExchange(1, 1, "When is the launch?", "It moves to May 4 [S1, N1].", LAUNCH_SOURCES);
      emit("chat:done", { meetingId: 1, question, answer });

      expect(await screen.findByRole("button", { name: "Show 1:05 in the transcript" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Show this in My notes" })).toBeInTheDocument();
      expect(screen.getByText("When is the launch?")).toBeInTheDocument();
      expect(screen.queryByText("Writing an answer…")).not.toBeInTheDocument();
    });

    it("shows a saved conversation and leaves out labels it has no source for", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      backend.state.chats.set(1, chatExchange(1, 1, "Who owns QA?", "Dana [S1] and maybe Sam [S4].", LAUNCH_SOURCES));
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await user.click(await screen.findByRole("tab", { name: "Chat" }));

      const answer = (await screen.findByText(/Dana/)).closest(".chat-message") as HTMLElement;
      expect(answer).toHaveTextContent("Dana 1:05 and maybe Sam.");
      expect(within(answer).getAllByRole("button")).toHaveLength(1);
    });

    it("shows the cited line in the transcript", async () => {
      const { user } = await openChat();
      await user.type(screen.getByLabelText("Ask about this meeting"), "When?{Enter}");
      const [question, answer] = chatExchange(1, 1, "When?", "May 4 [S1].", LAUNCH_SOURCES);
      emit("chat:done", { meetingId: 1, question, answer });

      await user.click(await screen.findByRole("button", { name: "Show 1:05 in the transcript" }));

      const line = screen.getByText("The launch moves to May 4.").closest("li")!;
      expect(line).toHaveFocus();
      expect(line).toHaveClass("is-cited");
    });

    it("opens My notes at the cited passage", async () => {
      const { user } = await openChat("- Hiring: two roles\n- Launch: May 4\n");
      await user.type(screen.getByLabelText("Ask about this meeting"), "When?{Enter}");
      const [question, answer] = chatExchange(1, 1, "When?", "May 4 [N1].", LAUNCH_SOURCES);
      emit("chat:done", { meetingId: 1, question, answer });

      await user.click(await screen.findByRole("button", { name: "Show this in My notes" }));

      expect(screen.getByRole("tab", { name: "My notes" })).toHaveAttribute("aria-selected", "true");
      const notes = screen.getByLabelText("Meeting notes") as HTMLTextAreaElement;
      await waitFor(() => expect(notes).toHaveFocus());
      expect(notes.value.slice(notes.selectionStart, notes.selectionEnd)).toBe("- Launch: May 4");
    });

    it("cancels an answer and gives the question back", async () => {
      const { backend, user } = await openChat();
      await user.type(screen.getByLabelText("Ask about this meeting"), "Who owns hiring?{Enter}");

      await user.click(screen.getByRole("button", { name: "Cancel" }));
      emit("chat:failed", { meetingId: 1, message: "the summary was cancelled", cancelled: true });

      expect(backend.state.chatCancelled).toBe(true);
      expect(await screen.findByText("Answer cancelled.")).toBeInTheDocument();
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("Who owns hiring?");
      expect(screen.getByRole("button", { name: "Ask" })).toBeEnabled();
    });

    it("explains a failed answer", async () => {
      const { user } = await openChat();
      await user.type(screen.getByLabelText("Ask about this meeting"), "When?{Enter}");

      emit("chat:failed", { meetingId: 1, message: "the model failed: out of memory", cancelled: false });

      expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't answer: the model failed: out of memory.");
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("When?");
    });

    it("explains why a question can't be asked and keeps it", async () => {
      const { backend, user } = await openChat();
      backend.state.askError = {
        kind: "conflict",
        message: "a summary is being written; wait for it to finish or cancel it",
      };

      await user.type(screen.getByLabelText("Ask about this meeting"), "When?");
      await user.click(screen.getByRole("button", { name: "Ask" }));

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "A summary is being written; wait for it to finish or cancel it.",
      );
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("When?");
      expect(screen.getByLabelText("Ask about this meeting")).toHaveAttribute("aria-invalid", "true");
    });

    it("limits a question to the length the core accepts", async () => {
      await openChat();

      expect(screen.getByLabelText("Ask about this meeting")).toHaveAttribute(
        "maxlength",
        String(chatQuestion.maxChars),
      );
    });

    it("adds a line with Shift-Return instead of asking", async () => {
      const { backend, user } = await openChat();

      await user.type(screen.getByLabelText("Ask about this meeting"), "First{Shift>}{Enter}{/Shift}second");

      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("First\nsecond");
      expect(backend.state.asked).toEqual([]);
    });

    it("shows an answer already being written when the meeting opens", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      backend.state.asking = 1;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await user.click(await screen.findByRole("tab", { name: "Chat" }));

      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    });

    it("offers the model setup in the Chat tab", async () => {
      const { backend, user } = await openChat(undefined, false);

      expect(await screen.findByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();
      expect(screen.queryByLabelText("Ask about this meeting")).not.toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();

      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      await user.click(await screen.findByRole("button", { name: "Import model file" }));
      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Chat" }));
      expect(await screen.findByLabelText("Ask about this meeting")).toBeInTheDocument();
    });

    it("shows one download in both the Chat and Summary tabs", async () => {
      const { backend, user } = await openChat(undefined, false);
      await user.click(
        within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }),
      );
      expect(document.querySelectorAll(".model-setup")).toHaveLength(2);
      expect(listenerCount("model:download-progress")).toBe(1);

      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(screen.getByRole("status")).toHaveTextContent("0.0 GB of 2.7 GB (0%)");
      emit("model:download-progress", {
        modelId: "qwen3.5-4b-q4_k_m",
        phase: "downloading",
        received: 1_370_468_944,
        total: 2_740_937_888,
      });
      expect(screen.getByRole("status")).toHaveTextContent("1.4 GB of 2.7 GB (50%)");
      await user.click(screen.getByRole("tab", { name: "Chat" }));
      expect(screen.getByRole("status")).toHaveTextContent("1.4 GB of 2.7 GB (50%)");

      backend.state.downloading = false;
      backend.state.model = testModel();
      emit("model:download-done", { model: testModel() });

      expect(await screen.findByLabelText("Ask about this meeting")).toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
      expect(document.querySelectorAll(".model-setup")).toHaveLength(0);
    });

    describe("a failed download", () => {
      async function failDownload() {
        const backend = fakeBackend([seedMeeting(1, "Sync"), seedMeeting(2, "Retro")]);
        const user = userEvent.setup();
        render(
          <StrictMode>
            <App />
          </StrictMode>,
        );
        await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
        await user.click(await screen.findByRole("tab", { name: "Summary" }));
        await user.click(
          within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }),
        );
        backend.state.downloading = false;
        emit("model:download-failed", {
          modelId: "qwen3.5-4b-q4_k_m",
          message: "there isn't enough free disk space for this model",
          cancelled: false,
        });
        expect(await screen.findByRole("alert")).toHaveTextContent("There isn't enough free disk space for this model.");
        return user;
      }

      it("shows its error in both tabs of the meeting", async () => {
        const user = await failDownload();

        await user.click(screen.getByRole("tab", { name: "Chat" }));

        expect(screen.getByRole("alert")).toHaveTextContent("There isn't enough free disk space for this model.");
      });

      it("clears its error after you open another meeting and come back", async () => {
        const user = await failDownload();

        await user.click(within(sidebar()).getByRole("button", { name: /Retro/ }));
        await user.click(await screen.findByRole("tab", { name: "Summary" }));
        expect(await screen.findByRole("group", { name: "Qwen3.5 4B" })).toBeInTheDocument();
        expect(screen.queryByRole("alert")).not.toBeInTheDocument();

        await user.click(within(sidebar()).getByRole("button", { name: /Sync/ }));
        await user.click(await screen.findByRole("tab", { name: "Summary" }));
        expect(await screen.findByRole("group", { name: "Qwen3.5 4B" })).toBeInTheDocument();
        expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      });

      it("clears its error after you open Settings", async () => {
        const user = await failDownload();

        await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

        expect(await screen.findByRole("group", { name: "Qwen3.5 4B" })).toBeInTheDocument();
        expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      });
    });
  });

  describe("export", () => {
    it("exports one meeting to the file the user picks", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      backend.state.pick = "/Users/me/Documents/design.md";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

      await user.click(await screen.findByRole("button", { name: "Export" }));

      expect(backend.state.dialogs).toEqual(["save 2026-10-03-meeting-1.md"]);
      expect(await screen.findByText("/Users/me/Documents/design.md")).toBeInTheDocument();
      expect(backend.state.savedTo).toBe("/Users/me/Documents/design.md");
    });

    it("does nothing when the save dialog is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      backend.state.pick = null;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

      await user.click(await screen.findByRole("button", { name: "Export" }));

      await waitFor(() => expect(backend.state.dialogs).toEqual(["save 2026-10-03-meeting-1.md"]));
      expect(backend.state.savedTo).toBeNull();
      expect(screen.queryByText(/Saved to/)).not.toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("exports all meetings from Settings", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = "/Users/me/Exports";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();
      expect(backend.state.exports).toEqual([{ ids: null, folder: "/Users/me/Exports" }]);
    });

    it("exports every meeting from Settings while a search filters the sidebar", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = "/out";
      const user = userEvent.setup();
      render(<App />);
      await user.type(await screen.findByRole("searchbox", { name: "Search meetings" }), "nothing matches this");
      await within(sidebar()).findByText(/No meetings match/);

      expect(within(sidebar()).queryByRole("button", { name: /Export all/ })).not.toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();
      expect(backend.state.exports).toEqual([{ ids: null, folder: "/out" }]);
    });

    it("selects meetings with Cmd-click and exports the selection", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      backend.state.pick = "/tmp/out";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /One/ }));

      await user.keyboard("{Meta>}");
      await user.click(within(sidebar()).getByRole("button", { name: /Three/ }));
      await user.keyboard("{/Meta}");

      expect(within(sidebar()).getByText("2 meetings selected")).toBeInTheDocument();
      expect(within(sidebar()).getByRole("button", { name: /^One, .*, selected$/ })).toBeInTheDocument();
      expect(within(sidebar()).getByRole("button", { name: /^Two, [^,]*$/ })).toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Export selected" }));
      expect(await within(sidebar()).findByText(/Exported 2 meetings/)).toBeInTheDocument();
      expect(backend.state.exports[0]?.ids).toEqual([1, 3]);
      expect(screen.getByLabelText("Meeting title")).toHaveValue("One");
    });

    it("selects a range with Shift-click and clears it", async () => {
      fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /One/ }));

      await user.keyboard("{Shift>}");
      await user.click(within(sidebar()).getByRole("button", { name: /Three/ }));
      await user.keyboard("{/Shift}");

      expect(within(sidebar()).getByText("3 meetings selected")).toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Clear" }));
      expect(within(sidebar()).queryByText(/selected/)).not.toBeInTheDocument();
    });

    it("lists meetings that failed to export", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.exportFailures = [{ title: "Two", message: "permission denied" }];
      backend.state.pick = "/locked";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText(/Exported 1 meeting to/)).toBeInTheDocument();
      expect(screen.getByText("Couldn't export 1 meeting:")).toBeInTheDocument();
      expect(screen.getByText("Two: permission denied")).toBeInTheDocument();
    });

    it("says when there are no meetings to export", async () => {
      const backend = fakeBackend();
      backend.state.pick = "/out";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText("There are no meetings to export yet.")).toBeInTheDocument();
    });

    it("exports nothing when the folder dialog is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = null;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      await waitFor(() => expect(screen.getByRole("button", { name: "Export all meetings" })).toBeEnabled());
      expect(backend.state.dialogs).toEqual(["folder"]);
      expect(backend.state.exports).toEqual([]);
      expect(screen.queryByText(/Exported/)).not.toBeInTheDocument();
    });

    it("keeps the last export's result when a later folder dialog is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = "/out";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));
      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();

      backend.state.pick = null;
      await user.click(screen.getByRole("button", { name: "Export all meetings" }));

      await waitFor(() => expect(backend.state.dialogs).toEqual(["folder", "folder"]));
      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Export all meetings" })).toBeEnabled();
    });
  });

  describe("settings", () => {
    async function openSettings(backendSeed: MeetingDetail[] = [seedMeeting(1, "Sync")]) {
      const backend = fakeBackend(backendSeed);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { level: 1, name: "Settings" });
      return { backend, user };
    }

    it("opens from the sidebar and closes when a meeting is chosen", async () => {
      const { user } = await openSettings();

      await user.click(within(sidebar()).getByRole("button", { name: /Sync/ }));

      expect(screen.queryByRole("heading", { level: 1, name: "Settings" })).not.toBeInTheDocument();
      expect(await screen.findByLabelText("Meeting title")).toHaveValue("Sync");
    });

    describe("open at login", () => {
      async function openWith(launchAtLogin: { enabled: boolean; needsApproval: boolean; available: boolean }) {
        const backend = fakeBackend([seedMeeting(1, "Sync")]);
        backend.state.launchAtLogin = launchAtLogin;
        const user = userEvent.setup();
        render(<App />);
        await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
        return { backend, user };
      }

      it("is off by default and turns on and off", async () => {
        const { backend, user } = await openWith({ enabled: false, needsApproval: false, available: true });
        const option = await screen.findByRole("checkbox", { name: "Open at login" });

        expect(option).not.toBeChecked();
        await user.click(option);
        await waitFor(() => expect(backend.state.launchAtLogin.enabled).toBe(true));
        expect(option).toBeChecked();
        await user.click(option);
        await waitFor(() => expect(backend.state.launchAtLogin.enabled).toBe(false));
      });

      it("explains when macOS is waiting for approval", async () => {
        await openWith({ enabled: true, needsApproval: true, available: true });

        expect(await screen.findByRole("checkbox", { name: "Open at login" })).toBeChecked();
        expect(screen.getByText(/System Settings > General > Login Items/)).toBeInTheDocument();
      });

      it("can't be turned on where the system has no login items", async () => {
        await openWith({ enabled: false, needsApproval: false, available: false });

        expect(await screen.findByRole("checkbox", { name: "Open at login" })).toBeDisabled();
        expect(screen.getByText(/isn't available on this system/)).toBeInTheDocument();
      });

      it("shows why a change failed", async () => {
        const { backend, user } = await openWith({ enabled: false, needsApproval: false, available: true });
        backend.state.launchAtLoginError = { kind: "unavailable", message: "couldn't change opening at login: denied" };

        await user.click(await screen.findByRole("checkbox", { name: "Open at login" }));

        expect(await screen.findByText(/couldn't change opening at login: denied/i)).toHaveAttribute("role", "alert");
      });
    });

    describe("vocabulary", () => {
      async function openWith(setup: (state: ReturnType<typeof fakeBackend>["state"]) => void = () => {}) {
        const backend = fakeBackend([seedMeeting(1, "Sync")]);
        setup(backend.state);
        const user = userEvent.setup();
        render(<App />);
        await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
        await screen.findByRole("button", { name: "Add term" });
        return { backend, user };
      }

      it("shows the saved terms and their mishearings", async () => {
        await openWith((state) => {
          state.vocabulary = [{ term: "Bluefin Ledger", heardAs: ["blue fin ledger", "bluefinn ledger"] }];
        });

        expect(screen.getByLabelText("Term 1")).toHaveValue("Bluefin Ledger");
        expect(screen.getByLabelText("Heard as, term 1")).toHaveValue("blue fin ledger, bluefinn ledger");
      });

      it("adds a term and reports the transcripts it corrected", async () => {
        const { backend, user } = await openWith((state) => (state.vocabularyUpdated = 3));

        await user.click(screen.getByRole("button", { name: "Add term" }));
        await user.type(screen.getByLabelText("Term 1"), "Corvina");
        await user.type(screen.getByLabelText("Heard as, term 1"), "corvena, core vina");
        await user.click(screen.getByRole("button", { name: "Save vocabulary" }));

        expect(await screen.findByRole("status")).toHaveTextContent("Saved. Corrected 3 transcript lines.");
        expect(backend.state.vocabulary).toEqual([{ term: "Corvina", heardAs: ["corvena", "core vina"] }]);
        expect(screen.getByLabelText("Heard as, term 1")).toHaveValue("corvena, core vina");
      });

      it("removes a term and skips empty rows when saving", async () => {
        const { backend, user } = await openWith((state) => {
          state.vocabulary = [
            { term: "Bluefin Ledger", heardAs: [] },
            { term: "Corvina", heardAs: [] },
          ];
        });

        await user.click(screen.getByRole("button", { name: "Remove term 1" }));
        await user.click(screen.getByRole("button", { name: "Add term" }));
        await user.click(screen.getByRole("button", { name: "Save vocabulary" }));

        expect(await screen.findByRole("status")).toHaveTextContent("Saved");
        expect(backend.state.vocabulary).toEqual([{ term: "Corvina", heardAs: [] }]);
      });

      it("adds the software terms that are missing, for you to save", async () => {
        const { backend, user } = await openWith((state) => {
          state.vocabulary = [{ term: "Async", heardAs: ["a sink"] }];
        });

        await user.click(screen.getByRole("button", { name: "Add software terms" }));

        expect(screen.getByRole("status")).toHaveTextContent(
          "Added 27 software terms. Save the vocabulary to keep them.",
        );
        expect(screen.getByLabelText("Term 1")).toHaveValue("Async");
        expect(screen.getByLabelText("Term 2")).toHaveValue("await");
        expect(screen.getByLabelText("Heard as, term 2")).toHaveValue("");
        expect(backend.state.vocabulary).toHaveLength(1);

        await user.click(screen.getByRole("button", { name: "Save vocabulary" }));

        expect(await screen.findByRole("status")).toHaveTextContent("Saved");
        expect(backend.state.vocabulary).toHaveLength(28);
        expect(backend.state.vocabulary[0]).toEqual({ term: "Async", heardAs: ["a sink"] });

        await user.click(screen.getByRole("button", { name: "Add software terms" }));

        expect(screen.getByRole("status")).toHaveTextContent("Every software term is already in your vocabulary.");
      });

      it("explains why a vocabulary can't be saved", async () => {
        const { user } = await openWith((state) => {
          state.vocabularyError = {
            kind: "invalid",
            message: 'the mishearing "cor-vena" can only contain letters, numbers, and spaces',
          };
        });

        await user.click(screen.getByRole("button", { name: "Add term" }));
        await user.type(screen.getByLabelText("Term 1"), "Corvina");
        await user.click(screen.getByRole("button", { name: "Save vocabulary" }));

        expect(await screen.findByRole("alert")).toHaveTextContent(
          'The mishearing "cor-vena" can only contain letters, numbers, and spaces.',
        );
      });
    });

    describe("summary instructions", () => {
      async function openWith(setup: (state: ReturnType<typeof fakeBackend>["state"]) => void = () => {}) {
        const backend = fakeBackend([seedMeeting(1, "Sync")]);
        setup(backend.state);
        const user = userEvent.setup();
        render(<App />);
        await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
        const section = await screen.findByRole("region", { name: "Summaries" });
        await within(section).findByText(/instructions are in use/);
        return { backend, user, section: within(section) };
      }

      it("shows the default instructions read-only, with the rules added after them", async () => {
        const { section } = await openWith();

        expect(section.getByText("The default instructions are in use.")).toBeInTheDocument();
        expect(section.getByLabelText("Default summary instructions")).toHaveTextContent("You write meeting notes");
        expect(section.queryByRole("textbox")).not.toBeInTheDocument();
        expect(section.getByLabelText("Rules always added to summary instructions").textContent).toBe(
          FAKE_READING_RULES,
        );
      });

      it("copies the default into an editor and saves your text", async () => {
        const { backend, user, section } = await openWith();

        await user.click(section.getByRole("button", { name: "Customize" }));
        const editor = section.getByRole("textbox", { name: "Your summary instructions" });
        expect(editor).toHaveValue(FAKE_DEFAULT_INSTRUCTIONS);
        await user.clear(editor);
        await user.type(editor, "List decisions only.");
        await user.click(section.getByRole("button", { name: "Save" }));

        expect(await section.findByRole("status")).toHaveTextContent("Saved. The next summary uses your instructions.");
        expect(backend.state.customInstructions).toBe("List decisions only.");
        expect(section.getByText("Your instructions are in use.")).toBeInTheDocument();
        expect(section.getByRole("button", { name: "Reset to default" })).toBeInTheDocument();
        expect(section.getByLabelText("Rules always added to summary instructions")).toBeInTheDocument();
      });

      it("shows saved instructions in the editor, and resets them to the default", async () => {
        const { backend, user, section } = await openWith((state) => (state.customInstructions = "Keep it short."));

        expect(section.getByRole("textbox", { name: "Your summary instructions" })).toHaveValue("Keep it short.");
        await user.click(section.getByRole("button", { name: "Reset to default" }));

        expect(await section.findByRole("status")).toHaveTextContent("Saved. Summaries use the default instructions.");
        expect(backend.state.customInstructions).toBeNull();
        expect(section.queryByRole("textbox")).not.toBeInTheDocument();
        expect(section.getByText("The default instructions are in use.")).toBeInTheDocument();
      });

      it("keeps the default when you save it unchanged or empty", async () => {
        const { backend, user, section } = await openWith();

        await user.click(section.getByRole("button", { name: "Customize" }));
        await user.click(section.getByRole("button", { name: "Save" }));
        expect(await section.findByRole("status")).toHaveTextContent("Summaries use the default instructions.");
        expect(backend.state.customInstructions).toBeNull();

        await user.click(section.getByRole("button", { name: "Customize" }));
        await user.clear(section.getByRole("textbox", { name: "Your summary instructions" }));
        await user.click(section.getByRole("button", { name: "Save" }));
        expect(await section.findByRole("status")).toHaveTextContent("Summaries use the default instructions.");
        expect(backend.state.customInstructions).toBeNull();
      });

      it("cancels customizing without saving", async () => {
        const { backend, user, section } = await openWith();

        await user.click(section.getByRole("button", { name: "Customize" }));
        await user.type(section.getByRole("textbox", { name: "Your summary instructions" }), " More.");
        await user.click(section.getByRole("button", { name: "Cancel" }));

        expect(section.queryByRole("textbox")).not.toBeInTheDocument();
        expect(backend.state.customInstructions).toBeNull();
      });

      it("counts characters as you type and refuses text over the limit", async () => {
        const { backend, user, section } = await openWith();

        await user.click(section.getByRole("button", { name: "Customize" }));
        const editor = section.getByRole("textbox", { name: "Your summary instructions" });
        await user.clear(editor);
        await user.type(editor, "Short.");
        expect(section.getByText("6 / 6,000 characters")).toBeInTheDocument();

        await user.clear(editor);
        await user.click(editor);
        await user.paste("x".repeat(6001));
        expect(section.getByText("6,001 / 6,000 characters")).toHaveClass("over");
        await user.click(section.getByRole("button", { name: "Save" }));

        expect(await section.findByRole("alert")).toHaveTextContent(
          "Summary instructions can be at most 6,000 characters.",
        );
        expect(backend.state.customInstructions).toBeNull();
        expect(editor).toHaveValue("x".repeat(6001));
      });
    });

    describe("check for updates", () => {
      async function openWith(setup: (state: ReturnType<typeof fakeBackend>["state"]) => void) {
        const backend = fakeBackend([seedMeeting(1, "Sync")]);
        setup(backend.state);
        const user = userEvent.setup();
        render(<App />);
        await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
        await screen.findByLabelText("Record from");
        return { backend, user };
      }

      it("contacts GitHub only when asked", async () => {
        const { backend, user } = await openWith(() => {});

        expect(await screen.findByRole("button", { name: "Check for updates" })).toBeInTheDocument();
        expect(backend.state.updateChecks).toBe(0);
        await user.click(screen.getByRole("button", { name: "Check for updates" }));
        await waitFor(() => expect(backend.state.updateChecks).toBe(1));
      });

      it("shows a newer release's notes and opens its page", async () => {
        const { backend, user } = await openWith((state) => {
          state.updateCheck = {
            current: "0.1.6",
            latest: "0.2.0",
            newer: true,
            notes: "### Improved\n\n- **Faster summaries.** (#90)",
          };
        });

        await user.click(await screen.findByRole("button", { name: "Check for updates" }));

        expect(await screen.findByText("Earshot Notes 0.2.0 is available. You have 0.1.6.")).toBeInTheDocument();
        expect(screen.getByRole("heading", { name: "Improved" })).toBeInTheDocument();
        expect(screen.getByText("Faster summaries.")).toBeInTheDocument();
        await user.click(screen.getByRole("button", { name: "Open download page" }));
        expect(backend.state.openedReleasePage).toBe("0.2.0");
      });

      it("says when you have the latest version", async () => {
        await openWith(() => {});

        await userEvent.click(await screen.findByRole("button", { name: "Check for updates" }));

        expect(await screen.findByText("You have the latest version, 0.1.6.")).toBeInTheDocument();
        expect(screen.queryByRole("button", { name: "Open download page" })).not.toBeInTheDocument();
      });

      it("explains a failed check", async () => {
        await openWith((state) => {
          state.updateCheckError = {
            kind: "unavailable",
            message: "couldn't reach GitHub, check your internet connection: dns lookup failed",
          };
        });

        await userEvent.click(await screen.findByRole("button", { name: "Check for updates" }));

        expect(await screen.findByRole("alert")).toHaveTextContent(
          "Couldn't reach GitHub, check your internet connection: dns lookup failed.",
        );
      });
    });

    it("chooses a microphone", async () => {
      const { backend, user } = await openSettings();
      const select = await screen.findByLabelText("Record from");

      expect(within(select).getByRole("option", { name: "System default (MacBook Pro Microphone)" })).toBeInTheDocument();
      await user.selectOptions(select, "USB Podcast Mic");

      expect(await screen.findByText("Saved")).toBeInTheDocument();
      expect(backend.state.inputDevice).toBe("usb");
      await user.selectOptions(select, "System default (MacBook Pro Microphone)");
      await waitFor(() => expect(backend.state.inputDevice).toBeNull());
    });

    it("shows and saves the speech detection levels", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.sensitivity = { me: "normal", them: "high" };
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const myVoice = await screen.findByLabelText("My voice");
      const participants = screen.getByLabelText("Meeting Participants");

      expect(myVoice).toHaveValue("normal");
      expect(participants).toHaveValue("high");
      await user.selectOptions(myVoice, "High");
      await user.selectOptions(participants, "Low");

      expect(await screen.findByText("Saved")).toBeInTheDocument();
      expect(backend.state.sensitivity).toEqual({ me: "high", them: "low" });
      expect(myVoice).toHaveValue("high");
      expect(participants).toHaveValue("low");
    });

    it("turns recording new meetings on and off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const record = await screen.findByRole("checkbox", { name: "Start recording when I create a new meeting" });

      expect(record).not.toBeChecked();
      await user.click(record);
      await waitFor(() => expect(backend.state.recordNewMeetings).toBe(true));
      expect(record).toBeChecked();
      await user.click(record);
      await waitFor(() => expect(backend.state.recordNewMeetings).toBe(false));
    });

    it("turns recording calls automatically on and off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const calls = await screen.findByRole("checkbox", { name: "Record calls automatically" });

      expect(
        screen.getByText(
          "Notices when Zoom, Slack, Discord, Microsoft Teams, or FaceTime uses the microphone for a few seconds. Calls in other apps or in a browser aren't recorded. A recording stops 5 seconds after the app lets go.",
        ),
      ).toBeInTheDocument();
      expect(
        screen.getByText(
          "When Zoom, Slack, Discord, Microsoft Teams, or FaceTime holds the microphone for a few seconds while you record, the recording stops 5 seconds after that app lets go. This works whether or not Record calls automatically is on.",
        ),
      ).toBeInTheDocument();
      expect(calls).not.toBeChecked();
      await user.click(calls);
      await waitFor(() => expect(backend.state.recordCalls).toBe(true));
      expect(calls).toBeChecked();
      expect(backend.state.recordNewMeetings).toBe(false);
      await user.click(calls);
      await waitFor(() => expect(backend.state.recordCalls).toBe(false));
    });

    it("stops a recording when its call ends by default, with recording calls off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const stop = await screen.findByRole("checkbox", { name: "Stop recording when a call ends" });

      expect(stop).toBeChecked();
      expect(screen.getByRole("checkbox", { name: "Record calls automatically" })).not.toBeChecked();
      await user.click(stop);
      await waitFor(() => expect(backend.state.stopWhenCallEnds).toBe(false));
      expect(stop).not.toBeChecked();
      await user.click(stop);
      await waitFor(() => expect(backend.state.stopWhenCallEnds).toBe(true));
      expect(backend.state.recordCalls).toBe(false);
    });

    it("explains why calls can't be watched and leaves the switch off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const calls = await screen.findByRole("checkbox", { name: "Record calls automatically" });
      const handle = backend.handle;
      vi.mocked(invoke).mockImplementation((command, args) =>
        command === "set_record_calls"
          ? Promise.reject({ kind: "unavailable", message: "couldn't watch for calls: no audio" })
          : handle(command, args),
      );

      await user.click(calls);

      expect(await screen.findByRole("alert")).toBeInTheDocument();
      expect(calls).not.toBeChecked();
      expect(backend.state.recordCalls).toBe(false);
    });

    it("asks first by default and saves what a call does, shown only while recording calls is on", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const calls = await screen.findByRole("checkbox", { name: "Record calls automatically" });
      expect(screen.queryByLabelText("When a call starts")).not.toBeInTheDocument();

      await user.click(calls);
      const start = await screen.findByLabelText("When a call starts");
      expect(start).toHaveValue("ask");
      await user.selectOptions(start, "Record right away");
      await waitFor(() => expect(backend.state.callStart).toBe("record"));
      expect(await screen.findByRole("status")).toHaveTextContent("Saved");

      await user.click(calls);
      await waitFor(() => expect(screen.queryByLabelText("When a call starts")).not.toBeInTheDocument());
    });

    it("warns that calls can't ask while notifications are off, until you record right away", async () => {
      const backend = fakeBackend();
      backend.state.recordCalls = true;
      backend.state.notificationPermission = "denied";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      expect(await screen.findByText(/Notifications are off for Earshot Notes/)).toBeInTheDocument();
      await user.selectOptions(screen.getByLabelText("When a call starts"), "Record right away");
      await waitFor(() => expect(screen.queryByText(/Notifications are off/)).not.toBeInTheDocument());
    });

    it("warns that calls can't ask until notifications are allowed", async () => {
      const backend = fakeBackend();
      backend.state.recordCalls = true;
      backend.state.notificationPermission = "notAsked";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      expect(await screen.findByText(/hasn't been allowed to show notifications yet/)).toBeInTheDocument();
      backend.state.notificationPermission = "allowed";
      window.dispatchEvent(new Event("focus"));
      await waitFor(() => expect(screen.queryByText(/hasn't been allowed/)).not.toBeInTheDocument());
    });

    it("checks notification permission again when the window comes back", async () => {
      const backend = fakeBackend();
      backend.state.recordCalls = true;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      await screen.findByLabelText("When a call starts");
      expect(screen.queryByText(/Notifications are off/)).not.toBeInTheDocument();

      backend.state.notificationPermission = "denied";
      window.dispatchEvent(new Event("focus"));

      expect(await screen.findByText(/Notifications are off for Earshot Notes/)).toBeInTheDocument();
    });

    it("turns summarizing on stop on and off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const summarize = await screen.findByRole("checkbox", { name: "Summarize a meeting when I stop recording" });

      expect(summarize).not.toBeChecked();
      await user.click(summarize);
      await waitFor(() => expect(backend.state.summarizeOnStop).toBe(true));
      expect(summarize).toBeChecked();
      expect(backend.state.recordNewMeetings).toBe(false);
      await user.click(summarize);
      await waitFor(() => expect(backend.state.summarizeOnStop).toBe(false));
    });

    it("turns color coding of speakers on and off", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const colors = await screen.findByRole("checkbox", { name: "Color code speakers in the transcript" });

      expect(colors).not.toBeChecked();
      await user.click(colors);
      await waitFor(() => expect(backend.state.colorSpeakers).toBe(true));
      expect(colors).toBeChecked();
      await user.click(colors);
      await waitFor(() => expect(backend.state.colorSpeakers).toBe(false));
    });

    it("explains a setting that couldn't be saved", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const summarize = await screen.findByRole("checkbox", { name: "Summarize a meeting when I stop recording" });
      const handle = backend.handle;
      vi.mocked(invoke).mockImplementation((command, args) =>
        command === "set_summarize_on_stop"
          ? Promise.reject({ kind: "internal", message: "the settings couldn't be saved" })
          : handle(command, args),
      );

      await user.click(summarize);

      expect(await screen.findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
      expect(summarize).not.toBeChecked();
    });

    describe("audio recordings", () => {
      async function openWith(setup: (state: ReturnType<typeof fakeBackend>["state"]) => void) {
        const backend = fakeBackend([seedMeeting(1, "Sync")]);
        setup(backend.state);
        const user = userEvent.setup();
        render(<App />);
        await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
        await screen.findByRole("heading", { name: "Audio recordings" });
        return { backend, user };
      }

      it("turns keeping audio on and off", async () => {
        const { backend, user } = await openWith(() => {});
        const keep = await screen.findByRole("checkbox", { name: "Keep audio recordings" });

        expect(keep).not.toBeChecked();
        await user.click(keep);
        await waitFor(() => expect(backend.state.keepAudio).toBe(true));
        expect(keep).toBeChecked();
        await user.click(keep);
        await waitFor(() => expect(backend.state.keepAudio).toBe(false));
      });

      it("deletes every recording after confirming and shows the new size", async () => {
        const { backend, user } = await openWith((state) => {
          state.recordingsSize = 1_234_000_000;
        });

        await user.click(await screen.findByRole("button", { name: "Delete all recordings (1.2 GB)" }));
        const confirm = screen.getByRole("group", { name: "Delete all recordings" });
        expect(within(confirm).getByRole("button", { name: "Cancel" })).toHaveFocus();
        await user.click(within(confirm).getByRole("button", { name: "Delete" }));

        expect(await screen.findByText("Deleted all recordings.")).toBeInTheDocument();
        expect(screen.getByRole("button", { name: "No recordings to delete" })).toBeDisabled();
        expect(backend.state.recordingsSize).toBe(0);
      });

      it("keeps the recordings when the confirmation is cancelled", async () => {
        const { backend, user } = await openWith((state) => {
          state.recordingsSize = 230_000_000;
        });

        await user.click(await screen.findByRole("button", { name: "Delete all recordings (230 MB)" }));
        await user.click(screen.getByRole("button", { name: "Cancel" }));

        expect(screen.getByRole("button", { name: "Delete all recordings (230 MB)" })).toHaveFocus();
        expect(backend.state.recordingsSize).toBe(230_000_000);
      });

      it("can't delete recordings while recording", async () => {
        await openWith((state) => {
          state.recording = 1;
          state.recordingsSize = 5_000_000;
        });

        const button = await screen.findByRole("button", { name: "Delete all recordings (5 MB)" });
        expect(button).toBeDisabled();
        expect(button).toHaveAccessibleDescription("Stop recording to delete recordings.");
      });

      it("says when there are no recordings", async () => {
        await openWith(() => {});

        expect(await screen.findByRole("button", { name: "No recordings to delete" })).toBeDisabled();
      });

      it("shows the recordings folder in Finder", async () => {
        const { backend, user } = await openWith(() => {});

        await user.click(await screen.findByRole("button", { name: "Show in Finder" }));

        await waitFor(() => expect(backend.state.shownRecordings).toBe(true));
      });
    });

    it("warns when the chosen microphone isn't connected", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.inputDevice = "unplugged-headset";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      expect(await screen.findByLabelText("Record from")).toHaveValue("unplugged-headset");
      expect(screen.getByText(/That microphone isn't connected/)).toBeInTheDocument();
    });

    it("switches the local AI model", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const recommended = testModel();
      const other = { ...testModel("/models/other.gguf"), id: "local-abc", displayName: "My fine-tune", source: "import" as const };
      backend.state.installed = [recommended, other];
      backend.state.model = recommended;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      const recommendedChoice = await screen.findByRole("radio", { name: /Qwen3.5 4B/ });
      expect(recommendedChoice).toBeChecked();
      const localModels = screen.getByRole("region", { name: "Local AI model" });
      expect(within(localModels).getAllByText("Selected")).toHaveLength(1);
      expect(recommendedChoice.closest("label")).toHaveTextContent("Selected");
      await user.click(screen.getByRole("radio", { name: /My fine-tune/ }));

      await waitFor(() => expect(backend.state.model?.id).toBe("local-abc"));
      expect(screen.getByRole("radio", { name: /My fine-tune/ })).toBeChecked();
      expect(within(localModels).getAllByText("Selected")).toHaveLength(1);
      expect(screen.getByRole("radio", { name: /My fine-tune/ }).closest("label")).toHaveTextContent("Selected");
    });

    it("shows and saves how long the local AI model stays loaded", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.installed = [testModel()];
      backend.state.model = testModel();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const keep = await screen.findByLabelText("Keep the model loaded");

      expect(keep).toHaveValue("fiveMinutes");
      expect(within(keep).getAllByRole("option").map((o) => o.textContent)).toEqual([
        "Never",
        "5 minutes",
        "15 minutes",
        "Always",
      ]);
      await user.selectOptions(keep, "Always");

      expect(await screen.findByText("Saved")).toBeInTheDocument();
      expect(backend.state.keepModelLoaded).toBe("always");
      expect(keep).toHaveValue("always");
    });

    it("offers to keep the model loaded only once a model is installed", async () => {
      await openSettings();

      await screen.findByRole("button", { name: "Download (2.7 GB)" });
      expect(screen.queryByLabelText("Keep the model loaded")).not.toBeInTheDocument();
    });

    it("shows the Hugging Face source of installed models it knows", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const other = { ...testModel("/models/other.gguf"), id: "local-abc", displayName: "My fine-tune" };
      backend.state.installed = [testModel(), other];
      backend.state.model = testModel();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const recommendedCard = (await screen.findByRole("radio", { name: /Qwen3.5 4B/ })).closest(".installed-model") as HTMLElement;
      const otherCard = screen.getByRole("radio", { name: /My fine-tune/ }).closest(".installed-model") as HTMLElement;

      expect(recommendedCard).toHaveTextContent("unsloth/Qwen3.5-4B-GGUF - Q4_K_M - 720bb03");
      expect(within(otherCard).queryByRole("button", { name: /GGUF/ })).not.toBeInTheDocument();
      await user.click(within(recommendedCard).getByRole("button", { name: "unsloth/Qwen3.5-4B-GGUF" }));

      expect(backend.state.openedModelPage).toBe("qwen3.5-4b-q4_k_m");
      expect(screen.getByRole("radio", { name: /Qwen3.5 4B/ })).toBeChecked();
    });

    it("removes a model after confirming, and can cancel", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const recommended = testModel();
      const other = { ...testModel("/models/other.gguf"), id: "local-abc", displayName: "My fine-tune" };
      backend.state.installed = [recommended, other];
      backend.state.model = recommended;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Remove My fine-tune" }));
      const confirm = screen.getByRole("group", { name: "Remove My fine-tune" });
      expect(confirm).toHaveTextContent("Delete it and free 2.7 GB? You can import it again later.");
      expect(within(confirm).getByRole("button", { name: "Cancel" })).toHaveFocus();
      await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
      expect(screen.getByRole("button", { name: "Remove My fine-tune" })).toHaveFocus();
      expect(backend.state.installed).toHaveLength(2);

      await user.click(screen.getByRole("button", { name: "Remove My fine-tune" }));
      await user.click(within(screen.getByRole("group", { name: "Remove My fine-tune" })).getByRole("button", { name: "Remove" }));

      await waitFor(() => expect(screen.queryByRole("radio", { name: /My fine-tune/ })).not.toBeInTheDocument());
      expect(backend.state.installed).toEqual([recommended]);
      expect(screen.getByRole("radio", { name: /Qwen3.5 4B/ })).toBeChecked();
    });

    it("switches to the remaining model when the selected one is removed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const recommended = testModel();
      const other = { ...testModel("/models/other.gguf"), id: "local-abc", displayName: "My fine-tune" };
      backend.state.installed = [recommended, other];
      backend.state.model = recommended;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Remove Qwen3.5 4B" }));
      await user.click(within(screen.getByRole("group", { name: "Remove Qwen3.5 4B" })).getByRole("button", { name: "Remove" }));

      expect(await screen.findByRole("radio", { name: /My fine-tune/ })).toBeChecked();
      expect(screen.queryByRole("radio", { name: /Qwen3.5 4B/ })).not.toBeInTheDocument();
    });

    it("offers the download again after removing the last model", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const recommended = { ...testModel(), source: "download" as const };
      backend.state.installed = [recommended];
      backend.state.model = recommended;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const card = await screen.findByRole("group", { name: "Qwen3.5 4B" });
      await waitFor(() => expect(within(card).getByText("Installed")).toBeInTheDocument());

      await user.click(screen.getByRole("button", { name: "Remove Qwen3.5 4B" }));
      expect(screen.getByRole("group", { name: "Remove Qwen3.5 4B" })).toHaveTextContent("You can download it again later.");
      await user.click(within(screen.getByRole("group", { name: "Remove Qwen3.5 4B" })).getByRole("button", { name: "Remove" }));

      await waitFor(() =>
        expect(within(screen.getByRole("region", { name: "Local AI model" })).queryByRole("radio")).not.toBeInTheDocument(),
      );
      expect(
        within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }),
      ).toBeInTheDocument();
    });

    it("shows a model as installed once its download finishes", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const card = await screen.findByRole("group", { name: "Qwen3.5 4B" });
      await user.click(within(card).getByRole("button", { name: "Download (2.7 GB)" }));
      expect(within(card).getByRole("status")).toHaveTextContent("0.0 GB of 2.7 GB (0%)");

      const downloaded = { ...testModel(), source: "download" as const };
      backend.state.downloading = false;
      backend.state.installed = [downloaded];
      backend.state.model = downloaded;
      emit("model:download-done", { model: downloaded });

      expect(await screen.findByRole("radio", { name: /Qwen3.5 4B/ })).toBeChecked();
      await waitFor(() =>
        expect(within(screen.getByRole("group", { name: "Qwen3.5 4B" })).getByText("Installed")).toBeInTheDocument(),
      );
    });

    it("shows an imported model as installed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      expect(
        within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }),
      ).toBeInTheDocument();
      backend.state.installed = [testModel("/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf")];

      await user.click(screen.getByRole("button", { name: "Import model file" }));

      await waitFor(() =>
        expect(within(screen.getByRole("group", { name: "Qwen3.5 4B" })).getByText("Installed")).toBeInTheDocument(),
      );
    });

    it("treats a model that's already gone as removed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.installed = [testModel()];
      backend.state.model = testModel();
      backend.state.removeError = { kind: "notFound", missing: "model", message: "model qwen3.5-4b-q4_k_m doesn't exist" };
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      await user.click(await screen.findByRole("button", { name: "Remove Qwen3.5 4B" }));
      backend.state.installed = [];
      backend.state.model = null;

      await user.click(within(screen.getByRole("group", { name: "Remove Qwen3.5 4B" })).getByRole("button", { name: "Remove" }));

      await waitFor(() =>
        expect(within(screen.getByRole("region", { name: "Local AI model" })).queryByRole("radio")).not.toBeInTheDocument(),
      );
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("explains when a model to select is no longer installed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const other = { ...testModel("/models/other.gguf"), id: "local-abc", displayName: "My fine-tune" };
      backend.state.installed = [testModel(), other];
      backend.state.model = testModel();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      const radio = await screen.findByRole("radio", { name: /My fine-tune/ });
      backend.state.installed = [testModel()];

      await user.click(radio);

      expect(await screen.findByRole("alert")).toHaveTextContent("That local AI model is no longer installed.");
      expect(screen.getByRole("alert")).not.toHaveTextContent("meeting");
    });

    it("explains why a model couldn't be removed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.installed = [testModel()];
      backend.state.model = testModel();
      backend.state.removeError = { kind: "conflict", message: "a summary is already being written; wait for it or cancel it" };
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Remove Qwen3.5 4B" }));
      await user.click(within(screen.getByRole("group", { name: "Remove Qwen3.5 4B" })).getByRole("button", { name: "Remove" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("A summary is already being written");
      expect(screen.getByRole("radio", { name: /Qwen3.5 4B/ })).toBeInTheDocument();
    });

    it("offers Whistle, selected, and Whisper to download", async () => {
      await openSettings();

      expect(await screen.findByRole("radio", { name: /Whistle/ })).toBeChecked();
      const whisper = screen.getByRole("radio", { name: /Whisper/ });
      expect(whisper).toBeDisabled();
      expect(screen.getByText("Fast and light, and works from the first launch.")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Download (574 MB)" })).toBeInTheDocument();
      expect(screen.getByText("large-v3-turbo-q5_0")).toBeInTheDocument();
    });

    it("downloads Whisper and shows its progress", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Download (574 MB)" }));

      expect(backend.state.whisperDownloading).toBe(true);
      expect(await screen.findByRole("progressbar", { name: "Downloading Whisper" })).toBeInTheDocument();
      expect(screen.getByRole("status")).toHaveTextContent("0 MB of 574 MB (0%)");
    });

    it("chooses a downloaded Whisper for new recordings", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.whisperInstalled = true;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("radio", { name: /Whisper/ }));

      expect(backend.state.transcriptionModel).toBe("whisper-large-v3-turbo-q5_0");
      await waitFor(() => expect(screen.getByRole("radio", { name: /Whisper/ })).toBeChecked());
    });

    it("removes Whisper and goes back to Whistle", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.whisperInstalled = true;
      backend.state.transcriptionModel = "whisper-large-v3-turbo-q5_0";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Remove Whisper" }));
      await user.click(
        within(screen.getByRole("group", { name: "Remove Whisper" })).getByRole("button", { name: "Remove" }),
      );

      await waitFor(() => expect(screen.getByRole("radio", { name: /Whistle/ })).toBeChecked());
      expect(backend.state.whisperInstalled).toBe(false);
      expect(screen.getByRole("button", { name: "Download (574 MB)" })).toBeInTheDocument();
    });

    it("explains when transcription is unavailable", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.transcriptionUnavailable = "no Whistle model found";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      expect(await screen.findByText("Transcription is unavailable: no Whistle model found.")).toBeInTheDocument();
    });
  });

  describe("first-run setup", () => {
    function firstRun(configure: (state: ReturnType<typeof fakeBackend>["state"]) => void = () => {}) {
      const backend = fakeBackend();
      backend.state.setupComplete = false;
      configure(backend.state);
      const user = userEvent.setup();
      render(<App />);
      return { backend, user };
    }

    it("shows the checklist until setup is finished", async () => {
      const { backend, user } = firstRun();

      expect(await screen.findByRole("heading", { level: 1, name: "Get set up" })).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Finish setup" }));

      expect(await screen.findByRole("heading", { name: "Start your first meeting" })).toBeInTheDocument();
      expect(backend.state.setupComplete).toBe(true);
    });

    it("includes a reminder about recording consent", async () => {
      firstRun();

      const item = (await screen.findByRole("heading", { level: 2, name: "Recording consent" })).closest("li");
      expect(item).not.toBeNull();
      expect(within(item as HTMLElement).getByText(CONSENT_NOTICE)).toBeInTheDocument();
    });

    it("asks for the microphone when macOS hasn't asked yet", async () => {
      const { user } = firstRun((state) => {
        state.micPermission = "notDetermined";
        state.systemAudioPermission = "notDetermined";
      });

      await user.click(await screen.findByRole("button", { name: "Allow microphone" }));

      expect(await screen.findByText("Allowed")).toBeInTheDocument();
    });

    it("links to Privacy settings when the microphone is blocked", async () => {
      const { backend, user } = firstRun((state) => {
        state.micPermission = "denied";
      });

      expect(await screen.findByText(/Turn on Earshot Notes in Privacy & Security > Microphone/)).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Open Microphone settings" }));

      expect(backend.state.openedPanes).toEqual(["microphone"]);
    });

    it("asks for system audio when macOS hasn't asked yet", async () => {
      const { user } = firstRun((state) => {
        state.systemAudioPermission = "notDetermined";
      });

      await user.click(await screen.findByRole("button", { name: "Allow system audio" }));

      const items = within(screen.getByRole("list"));
      expect(await items.findAllByText("Allowed")).toHaveLength(2);
    });

    it("links to Privacy settings when system audio is blocked", async () => {
      const { backend, user } = firstRun((state) => {
        state.systemAudioPermission = "notDetermined";
        state.systemAudioAnswer = "denied";
      });

      await user.click(await screen.findByRole("button", { name: "Allow system audio" }));
      expect(await screen.findByText(/System audio recording is off\. Turn on Earshot Notes in/)).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Open audio recording settings" }));

      expect(backend.state.openedPanes).toEqual(["systemAudio"]);
    });

    it("falls back to prompting without a status when macOS can't report it", async () => {
      const { user } = firstRun((state) => {
        state.systemAudioPermission = null;
        state.systemAudioAnswer = null;
      });

      await user.click(await screen.findByRole("button", { name: "Allow system audio" }));

      expect(await screen.findByText(/macOS asked for permission\. If you declined, turn on Earshot Notes in/)).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Allow system audio" })).not.toBeInTheDocument();
    });

    it("sends you to settings to add a local AI model", async () => {
      const { user } = firstRun();

      await user.click(await screen.findByRole("button", { name: "Add a local AI model" }));

      expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();
    });

    it("shows the local AI model when one is installed", async () => {
      firstRun((state) => {
        state.model = testModel();
      });

      expect(await screen.findByText("Ready, using Qwen3.5 4B")).toBeInTheDocument();
    });

    it("can be shown again from settings", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Show the setup checklist again" }));

      expect(await screen.findByRole("heading", { level: 1, name: "Get set up" })).toBeInTheDocument();
      expect(backend.state.setupComplete).toBe(false);
    });

    it("skips the system audio hint when permission is known to be granted", async () => {
      fakeBackend([seedMeeting(1, "Call")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
      await user.click(await screen.findByRole("button", { name: "Start recording" }));
      const transcript = screen.getByRole("complementary", { name: "Transcript" });

      expect(await within(transcript).findByText(/Listening/)).toBeInTheDocument();
      expect(within(transcript).queryByText(/Not seeing the other side/)).not.toBeInTheDocument();
    });
  });
});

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
