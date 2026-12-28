import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import type { MeetingDetail } from "../../lib/api";
import { FAKE_DEFAULT_INSTRUCTIONS, FAKE_READING_RULES, seedMeeting, testModel } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("App", () => {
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

    it("shows the recording overlay by default and turns it off and on", async () => {
      const { backend, user } = await openSettings();
      const overlay = await screen.findByRole("checkbox", { name: "Show recording overlay" });

      expect(overlay).toBeChecked();
      await user.click(overlay);
      await waitFor(() => expect(backend.state.showRecordingOverlay).toBe(false));
      expect(overlay).not.toBeChecked();
      await user.click(overlay);
      await waitFor(() => expect(backend.state.showRecordingOverlay).toBe(true));
    });

    it("keeps the recording overlay switch on when saving it fails", async () => {
      const { backend, user } = await openSettings();
      const overlay = await screen.findByRole("checkbox", { name: "Show recording overlay" });
      const handle = backend.handle;
      vi.mocked(invoke).mockImplementation((command, args) =>
        command === "set_recording_overlay"
          ? Promise.reject({ kind: "internal", message: "database is locked" })
          : handle(command, args),
      );

      await user.click(overlay);

      expect(await screen.findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
      expect(overlay).toBeChecked();
      expect(backend.state.showRecordingOverlay).toBe(true);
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

    async function leaveSettingsDuringAnImport() {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      let finishImport = () => {};
      backend.state.importDone = new Promise((resolve) => (finishImport = resolve));
      const user = userEvent.setup();
      render(
        <StrictMode>
          <App />
        </StrictMode>,
      );
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      await user.click(await screen.findByRole("button", { name: "Import model file" }));
      await user.click(within(sidebar()).getByRole("button", { name: /Sync/ }));
      await screen.findByRole("tab", { name: "My notes" });
      return { backend, user, finishImport: () => act(async () => finishImport()) };
    }

    it("still shows a running import after you leave Settings and return", async () => {
      const { backend, user, finishImport } = await leaveSettingsDuringAnImport();

      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

      const importing = await screen.findByRole("button", { name: "Importing…" });
      expect(importing).toBeDisabled();
      await user.click(importing);
      expect(backend.state.dialogs).toEqual(["model file"]);

      backend.state.installed = [testModel()];
      await finishImport();
      expect(await screen.findByRole("button", { name: "Import model file" })).toBeEnabled();
      expect(await screen.findByRole("radio", { name: /Qwen3.5 4B/ })).toBeInTheDocument();
    });

    async function startAnImport() {
      const { backend, user } = await openSettings();
      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      let finishImport = () => {};
      backend.state.importDone = new Promise((resolve) => (finishImport = resolve));
      await user.click(await screen.findByRole("button", { name: "Import model file" }));
      const [importId] = backend.state.importIds;
      const sendProgress = (step: object) => emit("model:import-progress", { importId, ...step });
      return { backend, user, sendProgress, finishImport: () => act(async () => finishImport()) };
    }

    const HALF_CHECKED = { step: "checking", done: 2_500_000_000, total: 5_000_000_000 };

    it("shows the step of an import and how much of it is done", async () => {
      const { sendProgress } = await startAnImport();
      expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();

      sendProgress({ step: "waiting" });
      expect(screen.getByText("Waiting for another import to finish…")).toBeInTheDocument();

      sendProgress(HALF_CHECKED);
      expect(screen.getByText("Checking the file: 2.5 GB of 5.0 GB (50%)")).toBeInTheDocument();
      expect(screen.getByRole("progressbar", { name: "Checking the file" })).toHaveValue(50);

      sendProgress({ step: "copying", done: 4_000_000_000, total: 5_000_000_000 });
      expect(screen.getByText("Copying the model: 4.0 GB of 5.0 GB (80%)")).toBeInTheDocument();
      expect(screen.getByRole("progressbar", { name: "Copying the model" })).toHaveValue(80);
    });

    it("stops an import when you cancel it, with no error", async () => {
      const { backend, user, sendProgress } = await startAnImport();
      sendProgress(HALF_CHECKED);

      await user.click(screen.getByRole("button", { name: "Cancel import" }));

      expect(await screen.findByRole("button", { name: "Import model file" })).toBeEnabled();
      expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(backend.state.model).toBeNull();
    });

    it("cancels a waiting import", async () => {
      const { user, sendProgress } = await startAnImport();
      sendProgress({ step: "waiting" });

      await user.click(screen.getByRole("button", { name: "Cancel import" }));

      expect(await screen.findByRole("button", { name: "Import model file" })).toBeEnabled();
    });

    it("keeps the progress of an import and its cancel button after you leave and return", async () => {
      const { user, sendProgress } = await startAnImport();
      sendProgress(HALF_CHECKED);
      await user.click(within(sidebar()).getByRole("button", { name: /Sync/ }));
      await screen.findByRole("tab", { name: "My notes" });
      sendProgress({ ...HALF_CHECKED, done: 3_000_000_000 });

      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

      expect(await screen.findByText("Checking the file: 3.0 GB of 5.0 GB (60%)")).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Cancel import" }));
      expect(await screen.findByRole("button", { name: "Import model file" })).toBeEnabled();
    });

    it("ignores progress that arrives after its import ended", async () => {
      const { backend, sendProgress, finishImport } = await startAnImport();
      sendProgress(HALF_CHECKED);
      backend.state.importError = { kind: "invalid", message: "that file isn't a GGUF model" };
      await finishImport();
      expect(await screen.findByRole("alert")).toHaveTextContent("That file isn't a GGUF model.");

      sendProgress(HALF_CHECKED);

      expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Import model file" })).toBeEnabled();
    });

    it("ignores the progress of another import", async () => {
      const { backend, sendProgress } = await startAnImport();
      sendProgress(HALF_CHECKED);

      emit("model:import-progress", { ...HALF_CHECKED, importId: Number(backend.state.importIds[0]) - 1, done: 0 });

      expect(screen.getByText("Checking the file: 2.5 GB of 5.0 GB (50%)")).toBeInTheDocument();
    });

    it("shows an import that failed while you were away", async () => {
      const { backend, user, finishImport } = await leaveSettingsDuringAnImport();
      backend.state.importError = { kind: "invalid", message: "that file isn't a GGUF model" };
      await finishImport();

      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("That file isn't a GGUF model.");
      expect(screen.getByRole("button", { name: "Import model file" })).toBeEnabled();
    });

    it("shows a download that failed while you were in a meeting", async () => {
      fakeBackend([seedMeeting(1, "Sync")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await screen.findByRole("tab", { name: "My notes" });
      emit("model:download-failed", { modelId: "qwen3.5-4b-q4_k_m", message: "the network is gone", cancelled: false });

      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("The network is gone.");
    });

    it("forgets a failed download after you saw it in a tab of the meeting and left", async () => {
      fakeBackend([seedMeeting(1, "Sync")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await screen.findByRole("tab", { name: "My notes" });
      emit("model:download-failed", { modelId: "qwen3.5-4b-q4_k_m", message: "the network is gone", cancelled: false });
      await user.click(screen.getByRole("tab", { name: "Chat" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("The network is gone.");

      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

      await screen.findByRole("button", { name: "Import model file" });
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("forgets a failed import after you saw it and left", async () => {
      const { backend, user, finishImport } = await leaveSettingsDuringAnImport();
      backend.state.importError = { kind: "invalid", message: "that file isn't a GGUF model" };
      await finishImport();
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await screen.findByRole("alert");

      await user.click(within(sidebar()).getByRole("button", { name: /Sync/ }));
      await screen.findByRole("tab", { name: "My notes" });
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

      await screen.findByRole("button", { name: "Import model file" });
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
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
});
