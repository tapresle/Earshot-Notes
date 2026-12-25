import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const MARK = "Mark important moment";
const transcript = () => within(screen.getByRole("complementary", { name: "Transcript" }));
const line = (text: string) => transcript().getByText(text).closest("li")!;
const isImportant = (text: string) =>
  within(line(text)).queryByText("Important:") !== null && transcript().getByText(text).tagName === "STRONG";

async function openMeeting({ recording = true, title = "Design sync" } = {}) {
  const backend = fakeBackend(
    [seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")],
    [
      segment(1, 1, "them", 10_000, "Hello everyone."),
      segment(2, 1, "them", 60_000, "The deadline moved to May."),
      segment(3, 1, "them", 200_000, "The budget is approved."),
    ],
  );
  backend.state.recording = recording ? 1 : null;
  const user = userEvent.setup();
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: new RegExp(`^${title},`) }));
  await screen.findByLabelText("Meeting title");
  return { backend, user };
}

describe("Mark an important moment", () => {
  it("marks the moment, confirms it, and shows its lines in bold", async () => {
    const { backend, user } = await openMeeting();
    backend.state.audioMs = 65_000;
    await transcript().findByText("The deadline moved to May.");
    let finishMark = () => {};
    backend.state.markDone = new Promise((resolve) => (finishMark = resolve));

    await user.click(await screen.findByRole("button", { name: MARK }));
    emit("marks:changed", { meetingId: 1 });
    expect(screen.queryByText("Moment marked.")).not.toBeInTheDocument();
    finishMark();

    expect(await screen.findByText("Moment marked.")).toBeInTheDocument();
    await waitFor(() => expect(isImportant("The deadline moved to May.")).toBe(true));
    expect(isImportant("Hello everyone.")).toBe(false);
    expect(isImportant("The budget is approved.")).toBe(false);
  });

  it("says why and confirms nothing when the mark isn't saved", async () => {
    const { backend, user } = await openMeeting();
    backend.state.markError = { kind: "conflict", message: "nothing is recording" };

    await user.click(await screen.findByRole("button", { name: MARK }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Nothing is recording.");
    expect(screen.queryByText("Moment marked.")).not.toBeInTheDocument();
    expect(backend.state.marks).toEqual([]);
  });

  it("offers no mark for a meeting that isn't recording", async () => {
    await openMeeting({ title: "Retro" });

    expect(await screen.findByRole("button", { name: "Start recording" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: MARK })).not.toBeInTheDocument();
  });

  it("shows a line in bold when it arrives after the click", async () => {
    const { backend } = await openMeeting();
    backend.state.marks = [{ id: 1, meetingId: 1, atMs: 302_000 }];
    await transcript().findByText("The budget is approved.");
    emit("marks:changed", { meetingId: 1 });

    emit("transcript:preview", { meetingId: 1, source: "them", startMs: 300_000, text: "We ship on" });
    await waitFor(() => expect(transcript().getByText("We ship on").tagName).toBe("STRONG"));
    emit("transcript:segment", segment(4, 1, "them", 300_000, "We ship on Friday."));

    expect(isImportant("We ship on Friday.")).toBe(true);
  });

  it("doesn't put speech that starts after the click in bold", async () => {
    const { backend } = await openMeeting();
    backend.state.marks = [{ id: 1, meetingId: 1, atMs: 202_000 }];
    await transcript().findByText("The budget is approved.");
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(isImportant("The budget is approved.")).toBe(true));

    emit("transcript:preview", { meetingId: 1, source: "them", startMs: 300_000, text: "Next topic" });

    expect((await transcript().findByText("Next topic")).tagName).not.toBe("STRONG");
  });

  it("says why when the marks can't be read, until a read works", async () => {
    const { backend } = await openMeeting();
    await transcript().findByText("Hello everyone.");
    backend.state.listMarksError = { kind: "internal", message: "disk full" };
    emit("marks:changed", { meetingId: 1 });
    expect(await transcript().findByRole("alert")).toHaveTextContent("Marked lines can't be shown.");

    backend.state.listMarksError = null;
    emit("marks:changed", { meetingId: 1 });

    await waitFor(() => expect(transcript().queryByRole("alert")).not.toBeInTheDocument());
  });

  it("reads the marks again when you try again", async () => {
    const { backend, user } = await openMeeting({ recording: false });
    await transcript().findByText("Hello everyone.");
    backend.state.listMarksError = { kind: "internal", message: "disk full" };
    emit("marks:changed", { meetingId: 1 });
    const retry = await transcript().findByRole("button", { name: "Try again" });

    await user.click(retry);
    expect(transcript().getByRole("alert")).toHaveTextContent("Marked lines can't be shown.");
    backend.state.listMarksError = null;
    backend.state.marks = [{ id: 1, meetingId: 1, atMs: 65_000 }];
    await user.click(transcript().getByRole("button", { name: "Try again" }));

    await waitFor(() => expect(isImportant("The deadline moved to May.")).toBe(true));
    expect(transcript().queryByRole("alert")).not.toBeInTheDocument();
  });

  it("ignores a change to the marks of another meeting", async () => {
    await openMeeting();
    await transcript().findByText("Hello everyone.");
    const reads = () => vi.mocked(invoke).mock.calls.filter(([command]) => command === "list_marks").length;
    await waitFor(() => expect(reads()).toBe(1));

    emit("marks:changed", { meetingId: 2 });

    expect(reads()).toBe(1);
  });

  it("keeps the newest marks when an older read finishes last", async () => {
    const { backend } = await openMeeting();
    await transcript().findByText("The budget is approved.");
    let finishOldRead = () => {};
    backend.state.marksRead = new Promise((resolve) => (finishOldRead = resolve));
    emit("marks:changed", { meetingId: 1 });
    backend.state.marksRead = null;
    backend.state.marks = [{ id: 1, meetingId: 1, atMs: 65_000 }];
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(isImportant("The deadline moved to May.")).toBe(true));

    await act(async () => finishOldRead());

    expect(isImportant("The deadline moved to May.")).toBe(true);
  });
});

describe("Remove a mark", () => {
  async function openMarked() {
    const opened = await openMeeting({ recording: false });
    opened.backend.state.marks = [
      { id: 1, meetingId: 1, atMs: 62_000 },
      { id: 2, meetingId: 1, atMs: 201_000 },
    ];
    await transcript().findByText("The budget is approved.");
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(isImportant("The deadline moved to May.")).toBe(true));
    return opened;
  }

  it("removes the marks on a line and keeps the others", async () => {
    const { backend, user } = await openMarked();
    let finishRemoval = () => {};
    backend.state.removeMarksDone = new Promise((resolve) => (finishRemoval = resolve));

    await user.click(transcript().getByRole("button", { name: "Remove mark from line at 1:00" }));
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(isImportant("The deadline moved to May.")).toBe(false));
    finishRemoval();

    expect(isImportant("The budget is approved.")).toBe(true);
    await waitFor(() => expect(line("The deadline moved to May.")).toHaveFocus());
  });

  it("leaves the focus where you moved it while the removal ran", async () => {
    const { backend, user } = await openMarked();
    let finishRemoval = () => {};
    backend.state.removeMarksDone = new Promise((resolve) => (finishRemoval = resolve));

    await user.click(transcript().getByRole("button", { name: "Remove mark from line at 1:00" }));
    await user.click(screen.getByLabelText("Meeting title"));
    await act(async () => finishRemoval());

    expect(screen.getByLabelText("Meeting title")).toHaveFocus();
  });

  it("says why at the line when the mark can't be removed", async () => {
    const { backend, user } = await openMarked();
    backend.state.removeMarksError = { kind: "internal", message: "disk full" };

    await user.click(transcript().getByRole("button", { name: "Remove mark from line at 1:00" }));

    expect(await within(line("The deadline moved to May.")).findByRole("alert")).toHaveTextContent(
      "The app couldn't read or write your meetings.",
    );
    expect(isImportant("The deadline moved to May.")).toBe(true);
  });

  it("hides why a removal failed once the line has no mark", async () => {
    const { backend, user } = await openMarked();
    backend.state.removeMarksError = { kind: "internal", message: "disk full" };
    await user.click(transcript().getByRole("button", { name: "Remove mark from line at 1:00" }));
    await within(line("The deadline moved to May.")).findByRole("alert");

    backend.state.marks = [];
    emit("marks:changed", { meetingId: 1 });

    await waitFor(() => expect(isImportant("The deadline moved to May.")).toBe(false));
    expect(transcript().queryByRole("alert")).not.toBeInTheDocument();
  });

  it("offers to remove a mark only on marked lines", async () => {
    await openMarked();

    expect(within(line("Hello everyone.")).queryByRole("button", { name: /Remove mark/ })).not.toBeInTheDocument();
  });
});
