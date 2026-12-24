import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { savedSummary, seedMeeting, segment, testModel } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const ORIGINAL = "## Next steps\n- Send the copy (Ava)";
const CORRECTED = "## Next steps\n- Send the copy (Ben)";

function backendWithSummary() {
  const backend = fakeBackend([seedMeeting(1, "Sync"), seedMeeting(2, "Standup")]);
  backend.state.model = testModel();
  backend.state.summaries.set(1, savedSummary(1, ORIGINAL));
  backend.state.summaries.set(2, savedSummary(2, "- Standup moved to ten"));
  return backend;
}

const openFromSidebar = async (user: ReturnType<typeof userEvent.setup>, title: string) =>
  user.click(await within(sidebar()).findByRole("button", { name: new RegExp(title) }));

async function openSummary() {
  const user = userEvent.setup();
  render(<App />);
  await openFromSidebar(user, "Sync");
  await user.click(await screen.findByRole("tab", { name: "Summary" }));
  await screen.findByText("Send the copy (Ava)");
  return user;
}

const editor = () => screen.getByRole("textbox", { name: "Summary text" });

async function openEditor(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole("button", { name: "Edit" }));
  return editor();
}

async function replaceText(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.clear(editor());
  if (text) await user.type(editor(), text);
}

describe("editing a summary", () => {
  it("saves your text and marks the summary as edited", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    expect(screen.queryByText("Edited")).not.toBeInTheDocument();

    expect(await openEditor(user)).toHaveValue(ORIGINAL);
    expect(editor()).toHaveFocus();
    await replaceText(user, CORRECTED);
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText("Send the copy (Ben)")).toBeInTheDocument();
    expect(screen.getByText("Edited")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit" })).toHaveFocus();
    expect(backend.state.summaries.get(1)?.bodyMarkdown).toBe(CORRECTED);
  });

  it("keeps your text in the editor when the save fails", async () => {
    const backend = backendWithSummary();
    backend.state.summaryEditError = { kind: "internal", message: "database error: disk full" };
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);

    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    expect(editor()).toHaveValue(CORRECTED);
    expect(editor()).toBeEnabled();

    backend.state.summaryEditError = null;
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Edited")).toBeInTheDocument();
  });

  it("refuses an empty summary and says why", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, "");

    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("A summary can't be empty.");
    expect(backend.state.summaries.get(1)?.bodyMarkdown).toBe(ORIGINAL);
  });

  it("drops your changes when you cancel", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.getByText("Send the copy (Ava)")).toBeInTheDocument();
    expect(screen.queryByText("Edited")).not.toBeInTheDocument();
    expect(backend.state.summaries.get(1)?.bodyMarkdown).toBe(ORIGINAL);
    expect(await openEditor(user)).toHaveValue(ORIGINAL);
  });

  it("shows HTML that you type as text", async () => {
    backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, "<b>Ship</b> Friday");

    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText("<b>Ship</b> Friday")).toBeInTheDocument();
  });

  it("can't be edited while a summary is written", async () => {
    backendWithSummary();
    await openSummary();
    expect(screen.getByRole("button", { name: "Edit" })).toBeInTheDocument();

    emit("summary:progress", { meetingId: 1, stage: "writing" });

    expect(await screen.findByText("Writing notes…")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
  });

  it("can't be summarized again while the editor is open", async () => {
    backendWithSummary();
    const user = await openSummary();
    expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();

    await openEditor(user);

    expect(screen.getByRole("button", { name: "Summarize" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled());
  });

  it("keeps an unsaved edit while you look at another meeting", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);

    await openFromSidebar(user, "Standup");
    await user.click(await screen.findByRole("tab", { name: "Summary" }));
    expect(await screen.findByText("Standup moved to ten")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Summary text" })).not.toBeInTheDocument();
    await openFromSidebar(user, "Sync");

    expect(await screen.findByRole("tab", { name: "Summary", selected: true })).toBeInTheDocument();
    expect(await screen.findByRole("textbox", { name: "Summary text" })).toHaveValue(CORRECTED);
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Send the copy (Ben)")).toBeInTheDocument();
    expect(backend.state.summaries.get(1)?.bodyMarkdown).toBe(CORRECTED);
    expect(backend.state.summaries.get(2)?.edited).toBe(false);
  });

  it("keeps an unsaved edit while you are in Settings", async () => {
    backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });
    await openFromSidebar(user, "Sync");

    expect(await screen.findByRole("textbox", { name: "Summary text" })).toHaveValue(CORRECTED);
  });

  it("closes the editor when a save finishes after you left the meeting", async () => {
    const backend = backendWithSummary();
    let finishSave = () => {};
    backend.state.summaryEditDone = new Promise((resolve) => (finishSave = resolve));
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);
    await user.click(screen.getByRole("button", { name: "Save" }));

    await openFromSidebar(user, "Standup");
    await openFromSidebar(user, "Sync");
    expect(await screen.findByRole("textbox", { name: "Summary text" })).toBeDisabled();
    finishSave();

    expect(await screen.findByText("Send the copy (Ben)")).toBeInTheDocument();
    expect(screen.getByText("Edited")).toBeInTheDocument();
  });

  it("doesn't take the focus while you type in the search", async () => {
    backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await openFromSidebar(user, "Standup");
    await screen.findByDisplayValue("Standup");
    const search = screen.getByRole("searchbox");
    await user.click(search);

    emit("meeting:open", { meetingId: 1 });

    expect(await screen.findByRole("textbox", { name: "Summary text" })).toBeInTheDocument();
    expect(search).toHaveFocus();
  });

  it("forgets a cancelled edit when you come back", async () => {
    backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    await openFromSidebar(user, "Standup");
    await openFromSidebar(user, "Sync");

    expect(await screen.findByRole("tab", { name: "My notes", selected: true })).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Summary text" })).not.toBeInTheDocument();
  });

  const editedSummary = () => ({ ...savedSummary(1, ORIGINAL), edited: true, canRestore: true });

  it("asks before a new summary replaces your edits", async () => {
    const backend = backendWithSummary();
    backend.state.summaries.set(1, editedSummary());
    const user = await openSummary();

    await user.click(screen.getByRole("button", { name: "Summarize" }));

    const dialog = within(await screen.findByRole("dialog", { name: "Replace your edited summary?" }));
    expect(dialog.getByText(/your edits don't carry over/)).toBeInTheDocument();
    expect(backend.state.summarizing).toBeNull();
    await user.click(dialog.getByRole("button", { name: "Summarize" }));

    expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.state.summarizing).toBe(1);
  });

  it("keeps your edits when you decline a new summary", async () => {
    const backend = backendWithSummary();
    backend.state.summaries.set(1, editedSummary());
    const user = await openSummary();
    await user.click(screen.getByRole("button", { name: "Summarize" }));

    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.state.summarizing).toBeNull();
    expect(screen.getByText("Edited")).toBeInTheDocument();
  });

  it("doesn't ask before it replaces a summary without edits", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();

    await user.click(screen.getByRole("button", { name: "Summarize" }));

    expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.state.summarizing).toBe(1);
  });

  it("restores the version before your edit, and your edit again", async () => {
    backendWithSummary();
    const user = await openSummary();
    expect(screen.queryByRole("button", { name: "Restore previous version" })).not.toBeInTheDocument();
    await openEditor(user);
    await replaceText(user, CORRECTED);
    await user.click(screen.getByRole("button", { name: "Save" }));

    await user.click(await screen.findByRole("button", { name: "Restore previous version" }));

    expect(await screen.findByText("Send the copy (Ava)")).toBeInTheDocument();
    expect(screen.queryByText("Edited")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Restore previous version" }));
    expect(await screen.findByText("Send the copy (Ben)")).toBeInTheDocument();
    expect(screen.getByText("Edited")).toBeInTheDocument();
  });

  it("explains a restore that failed and keeps the summary", async () => {
    const backend = backendWithSummary();
    backend.state.summaries.set(1, editedSummary());
    backend.state.summaryRestoreError = { kind: "internal", message: "database error: disk full" };
    const user = await openSummary();

    await user.click(screen.getByRole("button", { name: "Restore previous version" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    expect(screen.getByText("Send the copy (Ava)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Restore previous version" })).toBeEnabled();
  });

  const line = (meetingId: number, endMs: number) => ({
    ...segment(endMs, meetingId, "them", endMs - 2000, "One more thing."),
    endMs,
  });
  const PARTIAL = "Partial summary, up to 00:12:34 into the meeting.";
  const HINT = /To cover the rest, click/;

  it("says when the meeting goes past your edited summary, and offers a new one", async () => {
    const backend = backendWithSummary();
    backend.state.summaries.set(1, editedSummary());
    await openSummary();
    expect(screen.getByText("Summary of the whole meeting")).toBeInTheDocument();
    expect(screen.queryByText(HINT)).not.toBeInTheDocument();

    emit("transcript:segment", line(1, 754_001));

    expect(await screen.findByText(PARTIAL)).toBeInTheDocument();
    expect(screen.getByText(HINT)).toBeInTheDocument();
    expect(screen.getByText("Edited")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
  });

  it("calls a new summary whole when it covers the new lines", async () => {
    backendWithSummary();
    await openSummary();
    emit("transcript:segment", line(1, 800_000));
    await screen.findByText(PARTIAL);

    emit("summary:done", { meetingId: 1, summary: { ...savedSummary(1, "- All of it"), id: 9, uptoMs: 800_000 }, title: null });

    expect(await screen.findByText("Summary of the whole meeting")).toBeInTheDocument();
  });

  it("ignores lines that the summary covers and lines of other meetings", async () => {
    backendWithSummary();
    await openSummary();

    emit("transcript:segment", line(1, 754_000));
    emit("transcript:segment", line(2, 900_000));

    expect(screen.getByText("Summary of the whole meeting")).toBeInTheDocument();
    expect(screen.queryByText(PARTIAL)).not.toBeInTheDocument();
  });

  it("doesn't offer the rest while the meeting still records", async () => {
    const backend = backendWithSummary();
    backend.state.recording = 1;
    await openSummary();

    emit("transcript:segment", line(1, 754_001));

    expect(await screen.findByText(PARTIAL)).toBeInTheDocument();
    expect(screen.queryByText(HINT)).not.toBeInTheDocument();
  });

  it("asks before a new summary puts the edits of the version before it out of reach", async () => {
    const backend = backendWithSummary();
    backend.state.summaries.set(1, { ...savedSummary(1, ORIGINAL), canRestore: true });
    const user = await openSummary();

    await user.click(screen.getByRole("button", { name: "Summarize" }));

    const dialog = within(await screen.findByRole("dialog", { name: "Lose your earlier edits?" }));
    expect(dialog.getByText(/You can't restore them after a new summary/)).toBeInTheDocument();
    expect(backend.state.summarizing).toBeNull();
    await user.click(dialog.getByRole("button", { name: "Summarize" }));
    expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
  });

  it("keeps your text when a newer summary replaced the one you edited", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);
    backend.state.summaries.set(1, { ...savedSummary(1, "- Newer"), id: 5 });

    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "A newer summary replaced this one, so nothing was saved.",
    );
    expect(editor()).toHaveValue(CORRECTED);
    expect(editor()).toBeInvalid();
    expect(editor()).toHaveAccessibleDescription(/nothing was saved/);
    expect(backend.state.summaries.get(1)?.bodyMarkdown).toBe("- Newer");
  });

  it("shows your unsaved edit when the summary can't be read", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);
    await openFromSidebar(user, "Standup");
    await screen.findByDisplayValue("Standup");
    backend.state.summaryLoadError = { kind: "internal", message: "database error" };

    await openFromSidebar(user, "Sync");

    expect(await screen.findByRole("textbox", { name: "Summary text" })).toHaveValue(CORRECTED);
    await waitFor(() => expect(screen.getByRole("button", { name: "Save" })).toBeEnabled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows your unsaved edit without a local AI model", async () => {
    const backend = backendWithSummary();
    const user = await openSummary();
    await openEditor(user);
    await replaceText(user, CORRECTED);
    await openFromSidebar(user, "Standup");
    backend.state.model = null;

    await openFromSidebar(user, "Sync");

    expect(await screen.findByRole("textbox", { name: "Summary text" })).toHaveValue(CORRECTED);
  });

  it("returns the focus to Edit after you cancel", async () => {
    backendWithSummary();
    const user = await openSummary();
    await openEditor(user);

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.getByRole("button", { name: "Edit" })).toHaveFocus();
  });
});
