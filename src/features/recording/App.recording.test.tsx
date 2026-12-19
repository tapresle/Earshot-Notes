import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { CONSENT_NOTICE } from "./consent";
import type { MeetingOpen } from "../../lib/api";
import meetingOpen from "../../../src-tauri/tests/fixtures/shared/meeting-open.json";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

async function settleBackendCalls() {
  await act(() => Promise.allSettled(vi.mocked(invoke).mock.results.map((result) => result.value)));
}

const MUTED = "Your microphone is muted in Earshot Notes.";

beforeEach(resetTauriMocks);

describe("App", () => {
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

  it("says your microphone is muted while the recording is muted", async () => {
    const backend = fakeBackend([seedMeeting(1, "Call")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
    await user.click(await screen.findByRole("button", { name: "Start recording" }));
    await screen.findByRole("button", { name: "Stop recording" });
    expect(screen.queryByText(MUTED)).not.toBeInTheDocument();

    backend.state.muted = true;
    emit("recording:muted", { meetingId: 1, muted: true });

    expect(await screen.findByText(MUTED)).toBeInTheDocument();
  });

  it("stops saying your microphone is muted once the mute turns off", async () => {
    const backend = fakeBackend([seedMeeting(1, "Call")]);
    backend.state.recording = 1;
    backend.state.muted = true;
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
    expect(await screen.findByText(MUTED)).toBeInTheDocument();

    backend.state.muted = false;
    emit("recording:muted", { meetingId: 1, muted: false });

    await waitFor(() => expect(screen.queryByText(MUTED)).not.toBeInTheDocument());
  });

  it("says nothing about the mute in a meeting that isn't recording", async () => {
    const backend = fakeBackend([seedMeeting(1, "Call"), seedMeeting(2, "Other")]);
    backend.state.recording = 1;
    backend.state.muted = true;
    const user = userEvent.setup();
    render(<App />);

    await user.click(await within(sidebar()).findByRole("button", { name: /Other/ }));

    expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
    await settleBackendCalls();
    expect(screen.queryByText(MUTED)).not.toBeInTheDocument();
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
});
