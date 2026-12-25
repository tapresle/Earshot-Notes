import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { showSegment } from "./showSegment";
import type { MeetingDetail, TranscriptSegment } from "../../lib/api";
import speakerLabels from "../../../src-tauri/tests/fixtures/shared/speaker-labels.json";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";
import { nth } from "../../testing/nth";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const labelAndText = (item: HTMLElement) =>
  `${item.querySelector(".speaker")?.textContent}${item.querySelector("p")?.textContent}`;

describe("App", () => {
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

    it("shows a vocabulary change that you made in Settings", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")], [segment(1, 1, "me", 0, "Ask cora vina.")]);
      const user = await openSettingsFrom("Design sync");
      vi.mocked(invoke).mockImplementation((command, args) =>
        command === "list_transcript"
          ? Promise.resolve([segment(1, 1, "me", 0, "Ask Corvina.")])
          : backend.handle(command, args as Record<string, unknown>),
      );

      await user.click(within(sidebar()).getByRole("button", { name: /Design sync/ }));

      expect(await within(transcriptPane()!).findByText("Ask Corvina.")).toBeInTheDocument();
      expect(within(transcriptPane()!).queryByText("Ask cora vina.")).not.toBeInTheDocument();
    });

    it.each(["old text", "failure"])("ignores a late %s from before you opened Settings", async (late) => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      const finishReads: ((lines: TranscriptSegment[] | "fail") => void)[] = [];
      vi.mocked(invoke).mockImplementation((command, args) =>
        command === "list_transcript"
          ? new Promise((resolve, reject) =>
              finishReads.push((lines) => (lines === "fail" ? reject(new Error("disk full")) : resolve(lines))),
            )
          : backend.handle(command, args),
      );
      const user = await openSettingsFrom("Design sync");
      await user.click(within(sidebar()).getByRole("button", { name: /Design sync/ }));
      await waitFor(() => expect(finishReads).toHaveLength(2));

      await act(async () => nth(finishReads, 1)([segment(1, 1, "me", 0, "Ask Corvina.")]));
      await act(async () => nth(finishReads, 0)(late === "failure" ? "fail" : [segment(1, 1, "me", 0, "Ask cora vina.")]));

      expect(within(transcriptPane()!).getByText("Ask Corvina.")).toBeInTheDocument();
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
    expect(items.map(labelAndText)).toEqual([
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
    expect(items.map(labelAndText)).toEqual([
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
    expect(items.map(labelAndText)).toEqual([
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
});
