import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import transcriptLine from "../../../src-tauri/tests/fixtures/shared/transcript-line.json";
import type { MeetingDetail, VocabularyOffer } from "../../lib/api";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const transcript = () => within(screen.getByRole("complementary", { name: "Transcript" }));
const dialog = () => within(screen.getByRole("dialog", { name: "Edit line" }));
const field = () => dialog().getByRole("textbox", { name: "What was said" });
const commands = () => vi.mocked(invoke).mock.calls.map(([command]) => command);

async function openEditor(otherMeetings: MeetingDetail[] = []) {
  const backend = fakeBackend(
    [seedMeeting(1, "Design sync"), ...otherMeetings],
    [segment(1, 1, "me", 0, "Ask cora vina today."), segment(2, 1, "them", 4_000, "I will.", "Ava Stone")],
  );
  const user = userEvent.setup();
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: /^Design sync,/ }));
  await transcript().findByText("Ask cora vina today.");
  await user.click(transcript().getByRole("button", { name: "Edit line at 0:00" }));
  return { backend, user };
}

describe("Edit a transcript line", () => {
  it("saves the new text and shows it in the transcript", async () => {
    const { user } = await openEditor();
    expect(field()).toHaveValue("Ask cora vina today.");

    await user.clear(field());
    await user.type(field(), "Ask Corvina today.{Enter}");

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await transcript().findByText("Ask Corvina today.")).toBeInTheDocument();
    expect(transcript().queryByText("Ask cora vina today.")).not.toBeInTheDocument();
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("edit_transcript_line", { segmentId: 1, text: "Ask Corvina today." });
  });

  it("keeps your text and says why when the save fails", async () => {
    const { backend, user } = await openEditor();
    backend.state.editError = { kind: "internal", message: "disk full" };

    await user.clear(field());
    await user.type(field(), "Ask Corvina today.");
    await user.click(dialog().getByRole("button", { name: "Save" }));

    expect(await dialog().findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    expect(field()).toHaveValue("Ask Corvina today.");
    expect(transcript().getByText("Ask cora vina today.")).toBeInTheDocument();
  });

  it("refuses an empty line", async () => {
    const { user } = await openEditor();

    await user.clear(field());
    await user.type(field(), "   ");
    await user.click(dialog().getByRole("button", { name: "Save" }));

    expect(dialog().getByRole("alert")).toHaveTextContent("Type what was said.");
    expect(commands()).not.toContain("edit_transcript_line");
  });

  it("accepts as many characters as the core does", async () => {
    await openEditor();

    expect(field()).toHaveAttribute("maxlength", String(transcriptLine.maxChars));
  });

  it("returns the focus to your text when a save fails", async () => {
    const { backend, user } = await openEditor();
    backend.state.editError = { kind: "internal", message: "disk full" };

    await user.type(field(), " Please.");
    await user.click(dialog().getByRole("button", { name: "Save" }));
    await dialog().findByRole("alert");

    expect(field()).toHaveFocus();
  });

  it("keeps your text when a stopped recording opens another meeting", async () => {
    const { backend, user } = await openEditor([seedMeeting(2, "Retro")]);
    await user.clear(field());
    await user.type(field(), "Ask Corvina today.");

    emit("recording:changed", { meetingId: null });
    emit("recording:muted", { meetingId: 2, muted: false });
    emit("meeting:open", { meetingId: 2 });
    await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Retro"));

    expect(field()).toHaveValue("Ask Corvina today.");
    await user.click(dialog().getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await backend.handle("list_transcript", { meetingId: 1 })).toContainEqual(
      expect.objectContaining({ text: "Ask Corvina today.", edited: true }),
    );
    expect(transcript().queryByText("Ask Corvina today.")).not.toBeInTheDocument();
  });

  it("keeps an edit on screen when an older copy of the line arrives late", async () => {
    const { user } = await openEditor();
    await user.clear(field());
    await user.type(field(), "Ask Corvina today.{Enter}");
    await transcript().findByText("Edited");

    emit("transcript:segment", segment(1, 1, "me", 0, "Ask cora"));

    expect(transcript().getByText("Ask Corvina today.", { selector: "p" })).toBeInTheDocument();
  });

  it("shows a saved edit without a second read of the transcript", async () => {
    const { user } = await openEditor();
    const reads = () => commands().filter((command) => command === "list_transcript").length;
    const before = reads();

    await user.clear(field());
    await user.type(field(), "Ask Corvina today.{Enter}");
    await transcript().findByText("Edited");

    expect(reads()).toBe(before);
  });

  it("saves nothing when the text is the same or you cancel", async () => {
    const { user } = await openEditor();
    await user.click(dialog().getByRole("button", { name: "Save" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    await user.click(transcript().getByRole("button", { name: "Edit line at 0:00" }));
    await user.type(field(), " Please.");
    await user.click(dialog().getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(commands()).not.toContain("edit_transcript_line");
    expect(transcript().getByText("Ask cora vina today.")).toBeInTheDocument();
  });

  it("keeps your text while new lines arrive and when echo removal deletes the line", async () => {
    const { backend, user } = await openEditor();
    await user.clear(field());
    await user.type(field(), "Ask Corvina today.");

    emit("transcript:segment", segment(3, 1, "them", 8_000, "A new line."));
    emit("transcript:removed", { meetingId: 1, ids: [1] });
    backend.state.editError = { kind: "notFound", missing: "transcriptLine", message: "transcript line 1 doesn't exist" };

    expect(transcript().getByText("A new line.")).toBeInTheDocument();
    expect(field()).toHaveValue("Ask Corvina today.");
    await user.click(dialog().getByRole("button", { name: "Save" }));

    expect(await dialog().findByRole("alert")).toHaveTextContent("That line is no longer in the transcript.");
    expect(field()).toHaveValue("Ask Corvina today.");
  });
});

describe("Restore a transcript line", () => {
  async function editLine() {
    const opened = await openEditor();
    await opened.user.clear(field());
    await opened.user.type(field(), "Ask Corvina today.{Enter}");
    await transcript().findByText("Edited");
    return opened;
  }

  it("marks an edited line and restores what was heard", async () => {
    const { user } = await editLine();
    expect(await transcript().findAllByText("Edited")).toHaveLength(1);

    await user.click(transcript().getByRole("button", { name: "Edit line at 0:00" }));
    await user.click(dialog().getByRole("button", { name: "Restore original" }));

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await transcript().findByText("Ask cora vina today.")).toBeInTheDocument();
    expect(transcript().queryByText("Edited")).not.toBeInTheDocument();
  });

  it("offers no restore for a line that nobody edited", async () => {
    await openEditor();

    expect(dialog().queryByRole("button", { name: "Restore original" })).not.toBeInTheDocument();
    expect(transcript().queryByText("Edited")).not.toBeInTheDocument();
  });

  it("keeps the edit and says why when the restore fails", async () => {
    const { backend, user } = await editLine();
    backend.state.editError = { kind: "internal", message: "disk full" };

    await user.click(transcript().getByRole("button", { name: "Edit line at 0:00" }));
    await user.click(dialog().getByRole("button", { name: "Restore original" }));

    expect(await dialog().findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    expect(transcript().getByText("Ask Corvina today.", { selector: "p" })).toBeInTheDocument();
  });
});

describe("Teach the vocabulary from an edit", () => {
  const LEARN: VocabularyOffer = { kind: "learn", term: "Corvina", heardAs: "cora vina", lines: 12, meetings: 4 };
  const offer = () => within(screen.getByRole("dialog", { name: "Correct this everywhere?" }));

  async function saveWithOffer(vocabularyOffer: VocabularyOffer) {
    const backend = fakeBackend(
      [seedMeeting(1, "Design sync")],
      [segment(1, 1, "me", 0, "Ask cora vina today."), segment(2, 1, "them", 4_000, "Then cora vina calls.")],
    );
    backend.state.vocabularyOffer = vocabularyOffer;
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /^Design sync,/ }));
    await user.click(await transcript().findByRole("button", { name: "Edit line at 0:00" }));
    await user.clear(field());
    await user.type(field(), "Ask Corvina today.{Enter}");
    await screen.findByRole("dialog", { name: /everywhere|saved/ });
    return { backend, user };
  }

  it("shows the effect first and adds nothing until you accept", async () => {
    await saveWithOffer(LEARN);

    expect(offer().getByText(/heard as “cora vina”/)).toBeInTheDocument();
    expect(offer().getByText(/changes 12 lines in 4 meetings/)).toBeInTheDocument();
    expect(offer().getByRole("button", { name: "Not now" })).toHaveFocus();
    expect(transcript().getByText("Ask Corvina today.")).toBeInTheDocument();
    expect(commands()).not.toContain("add_mishearing");
  });

  it("corrects the other lines when you accept", async () => {
    const { user } = await saveWithOffer(LEARN);

    await user.click(offer().getByRole("button", { name: "Add to Vocabulary" }));

    expect(await transcript().findByText("Then Corvina calls.")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("add_mishearing", { term: "Corvina", heardAs: "cora vina" });
  });

  it("changes nothing else when you decline", async () => {
    const { backend, user } = await saveWithOffer(LEARN);

    await user.click(offer().getByRole("button", { name: "Not now" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(commands()).not.toContain("add_mishearing");
    expect(backend.state.vocabulary).toEqual([]);
    expect(transcript().getByText("Then cora vina calls.")).toBeInTheDocument();
  });

  it.each([
    [0, 0, "No other saved line changes. New recordings get the correction."],
    [1, 1, "This changes 1 line in 1 meeting, and new recordings get the correction."],
  ])("says what happens for %i lines", async (lines, meetings, text) => {
    await saveWithOffer({ ...LEARN, lines, meetings });

    expect(offer().getByText(text)).toBeInTheDocument();
  });

  it("says why when the vocabulary can't take the entry, and keeps the edit", async () => {
    const { user } = await saveWithOffer({
      kind: "blocked",
      term: "Corvina",
      heardAs: "cora vina",
      reason: "the vocabulary can have at most 200 terms",
    });
    const blocked = within(screen.getByRole("dialog", { name: "Your edit is saved" }));

    expect(blocked.getByText(/The vocabulary can have at most 200 terms\./)).toBeInTheDocument();
    expect(blocked.queryByRole("button", { name: "Add to Vocabulary" })).not.toBeInTheDocument();
    await user.click(blocked.getByRole("button", { name: "Close" }));

    expect(transcript().getByText("Ask Corvina today.")).toBeInTheDocument();
  });

  it("keeps the offer open and says why when adding fails", async () => {
    const { backend, user } = await saveWithOffer(LEARN);
    backend.state.vocabularyError = { kind: "invalid", message: "the vocabulary can have at most 200 terms" };

    await user.click(offer().getByRole("button", { name: "Add to Vocabulary" }));

    expect(await offer().findByRole("alert")).toHaveTextContent("The vocabulary can have at most 200 terms.");
    expect(offer().getByRole("button", { name: "Not now" })).toHaveFocus();
    expect(transcript().getByText("Ask Corvina today.")).toBeInTheDocument();
  });
});
