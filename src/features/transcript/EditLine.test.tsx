import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import transcriptLine from "../../../src-tauri/tests/fixtures/shared/transcript-line.json";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const transcript = () => within(screen.getByRole("complementary", { name: "Transcript" }));
const dialog = () => within(screen.getByRole("dialog", { name: "Edit line" }));
const field = () => dialog().getByRole("textbox", { name: "What was said" });
const commands = () => vi.mocked(invoke).mock.calls.map(([command]) => command);

async function openEditor() {
  const backend = fakeBackend(
    [seedMeeting(1, "Design sync")],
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
    expect(transcript().getByText("Ask Corvina today.")).toBeInTheDocument();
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

    act(() => emit("transcript:segment", segment(3, 1, "them", 8_000, "A new line.")));
    act(() => emit("transcript:removed", { meetingId: 1, ids: [1] }));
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
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    return opened;
  }

  it("marks an edited line and restores what was heard", async () => {
    const { user } = await editLine();
    expect(transcript().getAllByText("Edited")).toHaveLength(1);

    await user.click(transcript().getByRole("button", { name: "Edit line at 0:00" }));
    await user.click(dialog().getByRole("button", { name: "Restore original" }));

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(transcript().getByText("Ask cora vina today.")).toBeInTheDocument();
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
