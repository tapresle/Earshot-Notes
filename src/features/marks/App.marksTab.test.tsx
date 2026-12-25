import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { seedMeeting, segment, type FakeBackend } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const transcript = () => within(screen.getByRole("complementary", { name: "Transcript" }));
const tabs = () => screen.getAllByRole("tab").map((tab) => tab.textContent);
const marksTab = () => screen.findByRole("tab", { name: "Marks" });
const panel = () => within(screen.getByRole("tabpanel", { name: "Marks" }));
const entries = () => panel().getAllByRole("listitem");
const entry = (index: number) => entries()[index]!;
const openTab = () => screen.getByRole("tab", { selected: true }).textContent;

const DEADLINE = 65_000;
const BUDGET = 202_000;
const SILENCE = 400_000;

function setMarks(backend: FakeBackend, ...times: number[]) {
  backend.state.marks = times.map((atMs, index) => ({ id: index + 1, meetingId: 1, atMs }));
}

async function openMeeting(times: number[], prepare: (backend: FakeBackend) => void = () => {}) {
  const backend = fakeBackend(
    [seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")],
    [
      segment(1, 1, "them", 10_000, "Hello everyone."),
      segment(2, 1, "them", 50_000, "The deadline moved to May.", "Ava Stone"),
      segment(3, 1, "me", 60_000, "Then we start on Monday."),
      segment(4, 1, "them", 200_000, "The budget is approved."),
    ],
  );
  setMarks(backend, ...times);
  prepare(backend);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: /^Design sync,/ }));
  await screen.findByLabelText("Meeting title");
  return { backend, user };
}

async function openMarks(times: number[], prepare?: (backend: FakeBackend) => void) {
  const opened = await openMeeting(times, prepare);
  await opened.user.click(await marksTab());
  return opened;
}

describe("The Marks tab", () => {
  it("shows after Chat for a meeting with a mark", async () => {
    await openMeeting([DEADLINE]);

    await marksTab();

    expect(tabs()).toEqual(["My notes", "Summary", "Chat", "Marks"]);
  });

  it("doesn't show for a meeting without marks, or for the marks of another meeting", async () => {
    await openMeeting([], (backend) => {
      backend.state.marks = [{ id: 1, meetingId: 2, atMs: DEADLINE }];
    });
    await transcript().findByText("Hello everyone.");
    const listed = vi.mocked(invoke).mock.calls.findIndex(([command]) => command === "list_marks");
    expect(listed).not.toBe(-1);
    await act(async () => void (await vi.mocked(invoke).mock.results[listed]!.value));

    expect(tabs()).toEqual(["My notes", "Summary", "Chat"]);
  });

  it("appears with the first mark of a recording and leaves the open tab open", async () => {
    const { backend, user } = await openMeeting([], (fake) => {
      fake.state.recording = 1;
      fake.state.audioMs = DEADLINE;
    });
    await user.click(screen.getByRole("tab", { name: "Summary" }));

    await user.click(await screen.findByRole("button", { name: "Mark important moment" }));
    emit("marks:changed", { meetingId: 1 });

    await marksTab();
    expect(backend.state.marks).toHaveLength(1);
    expect(openTab()).toBe("Summary");
  });

  it("lists each mark in time order with its lines and speakers", async () => {
    await openMarks([BUDGET, DEADLINE]);

    await waitFor(() => expect(entries()).toHaveLength(2));
    expect(entry(0)).toHaveTextContent(/^1:05/);
    expect(entry(0)).toHaveTextContent(/Ava Stone 0:50 The deadline moved to May\. ?Me 1:00 Then we start on Monday\./);
    expect(entry(1)).toHaveTextContent(/^3:22 ?Meeting Participants 3:20 The budget is approved\./);
  });

  it("shows no lines outside a mark", async () => {
    await openMarks([DEADLINE, BUDGET]);

    await panel().findByText("The budget is approved.");
    expect(panel().queryByText("Hello everyone.")).not.toBeInTheDocument();
    expect(within(entry(0)).queryByText("The budget is approved.")).not.toBeInTheDocument();
  });

  it("keeps two close marks apart, even when they share lines", async () => {
    await openMarks([62_000, DEADLINE]);

    await waitFor(() => expect(panel().getAllByText("The deadline moved to May.")).toHaveLength(2));
    expect(entries()).toHaveLength(2);
  });

  it("says when no one spoke near a mark, and offers no link", async () => {
    await openMarks([SILENCE]);

    expect(await panel().findByText("No speech near this mark.")).toBeInTheDocument();
    expect(entry(0)).toHaveTextContent(/^6:40/);
    expect(within(entry(0)).queryByRole("button", { name: /^6:40/ })).not.toBeInTheDocument();
  });

  it("doesn't say that no one spoke while the transcript loads", async () => {
    let finishLoad = () => {};
    const loaded = new Promise<void>((resolve) => (finishLoad = resolve));
    await openMarks([DEADLINE], (backend) => {
      vi.mocked(invoke).mockImplementation(async (command, args) => {
        if (command === "list_transcript") await loaded;
        return backend.handle(command, args);
      });
    });

    expect(panel().getByText("Loading transcript…")).toBeInTheDocument();
    expect(panel().queryByText("No speech near this mark.")).not.toBeInTheDocument();
    finishLoad();

    expect(await panel().findByText("The deadline moved to May.")).toBeInTheDocument();
  });

  it("doesn't say that no one spoke when the transcript can't be read", async () => {
    await openMarks([DEADLINE], (backend) => {
      vi.mocked(invoke).mockImplementation(async (command, args) => {
        if (command === "list_transcript") throw { kind: "internal", message: "disk full" };
        return backend.handle(command, args);
      });
    });

    expect(await panel().findByText("The lines can't be shown.")).toBeInTheDocument();
    expect(panel().queryByText("No speech near this mark.")).not.toBeInTheDocument();

    emit("transcript:segment", segment(5, 1, "them", 64_000, "A new line."));

    expect(panel().getByText("The lines can't be shown.")).toBeInTheDocument();
    expect(within(entry(0)).queryByRole("button", { name: /^1:05/ })).not.toBeInTheDocument();
  });
});

describe("The Marks tab follows the transcript", () => {
  it("shows a line that arrives late", async () => {
    await openMarks([SILENCE]);
    await panel().findByText("No speech near this mark.");

    emit("transcript:segment", segment(5, 1, "them", 398_000, "We ship on Friday."));

    expect(await panel().findByText("We ship on Friday.")).toBeInTheDocument();
    expect(panel().queryByText("No speech near this mark.")).not.toBeInTheDocument();
  });

  it("drops a line that echo removal deletes", async () => {
    await openMarks([DEADLINE]);
    await panel().findByText("Then we start on Monday.");

    emit("transcript:removed", { meetingId: 1, ids: [3] });

    await waitFor(() => expect(panel().queryByText("Then we start on Monday.")).not.toBeInTheDocument());
    expect(panel().getByText("The deadline moved to May.")).toBeInTheDocument();
  });

  it("shows an edited line and not its old text", async () => {
    const { user } = await openMarks([DEADLINE]);
    await user.click(await transcript().findByRole("button", { name: "Edit line at 0:50" }));
    const field = within(screen.getByRole("dialog", { name: "Edit line" })).getByRole("textbox");

    await user.clear(field);
    await user.type(field, "The deadline moved to June.{Enter}");

    expect(await panel().findByText("The deadline moved to June.")).toBeInTheDocument();
    expect(panel().queryByText("The deadline moved to May.")).not.toBeInTheDocument();
  });

  it("shows a renamed speaker and not the old name", async () => {
    const { user } = await openMarks([DEADLINE]);
    await user.click(await transcript().findByRole("button", { name: "Rename Ava Stone" }));
    const field = within(screen.getByRole("dialog", { name: "Rename Ava Stone" })).getByRole("combobox");

    await user.clear(field);
    await user.type(field, "Cy Park{Enter}");

    expect(await panel().findByText("Cy Park")).toBeInTheDocument();
    expect(panel().queryByText("Ava Stone")).not.toBeInTheDocument();
  });
});

describe("Go from a mark to the transcript", () => {
  const line = (text: string) => transcript().getByText(text).closest("li")!;
  const link = () => panel().findByRole("button", { name: /^1:05 .*The deadline moved to May\./ });

  it("highlights the first marked line and keeps the Marks tab open", async () => {
    const { user } = await openMarks([DEADLINE, BUDGET]);

    await user.click(await link());

    expect(line("The deadline moved to May.")).toHaveClass("is-cited");
    expect(line("The deadline moved to May.")).toHaveFocus();
    expect(line("Then we start on Monday.")).not.toHaveClass("is-cited");
    expect(line("The budget is approved.")).not.toHaveClass("is-cited");
    expect(openTab()).toBe("Marks");
  });

  it("works with the keyboard", async () => {
    const { user } = await openMarks([DEADLINE]);
    (await link()).focus();

    await user.keyboard("{Enter}");

    expect(line("The deadline moved to May.")).toHaveClass("is-cited");
    expect(openTab()).toBe("Marks");
  });
});

describe("Remove one mark from its entry", () => {
  const removeButton = (time: string) => panel().findByRole("button", { name: `Remove mark at ${time}` });
  const notesTab = () => screen.getByRole("tab", { name: "My notes" });
  const isBold = (text: string) => transcript().getByText(text).tagName === "STRONG";

  function holdRemoval(backend: FakeBackend) {
    let finish = () => {};
    backend.state.removeMarksDone = new Promise((resolve) => (finish = resolve));
    return () => act(async () => finish());
  }

  it("keeps another mark that covers the same lines", async () => {
    const { user } = await openMarks([62_000, DEADLINE]);

    await user.click(await removeButton("1:02"));
    emit("marks:changed", { meetingId: 1 });

    await waitFor(() => expect(entries()).toHaveLength(1));
    expect(entry(0)).toHaveTextContent(/^1:05.*The deadline moved to May\./);
    expect(isBold("The deadline moved to May.")).toBe(true);
    expect(openTab()).toBe("Marks");
  });

  it("removes a mark that covers no line", async () => {
    const { user } = await openMarks([DEADLINE, SILENCE]);

    await user.click(await removeButton("6:40"));
    emit("marks:changed", { meetingId: 1 });

    await waitFor(() => expect(entries()).toHaveLength(1));
    expect(entry(0)).toHaveTextContent(/^1:05/);
  });

  it.each([
    { removed: "1:05", focused: /^3:22/, answer: "before the list changes" },
    { removed: "1:05", focused: /^3:22/, answer: "after the list changes" },
    { removed: "3:22", focused: /^1:05/, answer: "after the list changes" },
  ])("moves the focus from $removed to the entry beside it when the answer comes $answer", async ({ removed, focused, answer }) => {
    const { backend, user } = await openMarks([DEADLINE, BUDGET]);
    const finishRemoval = holdRemoval(backend);

    await user.click(await removeButton(removed));
    if (answer === "before the list changes") await finishRemoval();
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(entries()).toHaveLength(1));
    await finishRemoval();

    expect(entry(0)).toHaveTextContent(focused);
    expect(entry(0)).toHaveFocus();
  });

  it("leaves the focus where you moved it while the removal ran", async () => {
    const { backend, user } = await openMarks([DEADLINE, BUDGET]);
    const finishRemoval = holdRemoval(backend);

    await user.click(await removeButton("1:05"));
    await user.click(screen.getByLabelText("Meeting title"));
    await finishRemoval();

    expect(screen.getByLabelText("Meeting title")).toHaveFocus();
  });

  it("keeps the entry and says why when the removal fails", async () => {
    const { backend, user } = await openMarks([DEADLINE, BUDGET]);
    backend.state.removeMarksError = { kind: "internal", message: "disk full" };

    await user.click(await removeButton("1:05"));

    expect(await within(entry(0)).findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    expect(entry(0)).toHaveTextContent(/^1:05/);
    expect(within(entry(1)).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("opens My notes with the focus on its tab when the last mark goes away", async () => {
    const { user } = await openMarks([DEADLINE]);

    await user.click(await removeButton("1:05"));
    emit("marks:changed", { meetingId: 1 });

    await waitFor(() => expect(tabs()).toEqual(["My notes", "Summary", "Chat"]));
    expect(openTab()).toBe("My notes");
    expect(notesTab()).toHaveFocus();
  });

  it("keeps the focus on the transcript line when you remove the last mark there", async () => {
    const { backend, user } = await openMarks([62_000]);
    const finishRemoval = holdRemoval(backend);

    await user.click(await transcript().findByRole("button", { name: "Remove mark from line at 0:50" }));
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(tabs()).not.toContain("Marks"));
    expect(notesTab()).not.toHaveFocus();
    await finishRemoval();

    expect(openTab()).toBe("My notes");
    expect(transcript().getByText("The deadline moved to May.").closest("li")).toHaveFocus();
  });

  it("doesn't open the Marks tab again by itself when you make a new mark", async () => {
    const { backend, user } = await openMarks([DEADLINE]);
    await user.click(await removeButton("1:05"));
    emit("marks:changed", { meetingId: 1 });
    await waitFor(() => expect(tabs()).not.toContain("Marks"));

    setMarks(backend, BUDGET);
    emit("marks:changed", { meetingId: 1 });

    await marksTab();
    expect(openTab()).toBe("My notes");
  });
});

describe("When the marks can't be read", () => {
  const unreadable = (backend: FakeBackend) => {
    backend.state.listMarksError = { kind: "internal", message: "disk full" };
  };

  it("opens My notes with the focus on its tab when a new read finds no marks", async () => {
    const { backend, user } = await openMarks([], unreadable);
    backend.state.listMarksError = null;

    await user.click(panel().getByRole("button", { name: "Try again" }));

    await waitFor(() => expect(tabs()).not.toContain("Marks"));
    expect(screen.getByRole("tab", { name: "My notes" })).toHaveFocus();
  });

  it("keeps the tab, says why, and shows the marks when you try again", async () => {
    const { backend, user } = await openMarks([DEADLINE], unreadable);
    expect(panel().getByText(/^Marks can't be shown\./)).toHaveTextContent("The app couldn't read or write your meetings.");

    await user.click(panel().getByRole("button", { name: "Try again" }));
    expect(panel().getByText(/^Marks can't be shown\./)).toBeInTheDocument();
    backend.state.listMarksError = null;
    await user.click(panel().getByRole("button", { name: "Try again" }));

    expect(await panel().findByText("The deadline moved to May.")).toBeInTheDocument();
    expect(panel().queryByText(/^Marks can't be shown\./)).not.toBeInTheDocument();
    expect(screen.getByRole("tabpanel", { name: "Marks" })).toContainElement(document.activeElement as HTMLElement);
  });
});
