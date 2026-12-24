import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";
import { fakeClipboard } from "../../testing/clipboard";
import { savedSummary, seedMeeting, segment, testModel } from "../../testing/fakeBackend";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const summaryTab = () => within(screen.getByRole("tabpanel", { name: "Summary" }));
const copyButton = () => summaryTab().findByRole("button", { name: "Copy" });

async function openSummary(body: string | null = "## Decisions\n- Cut travel") {
  const backend = fakeBackend([seedMeeting(1, "Sync")]);
  backend.state.model = testModel();
  if (body !== null) backend.state.summaries.set(1, savedSummary(1, body));
  const user = userEvent.setup();
  const clipboard = fakeClipboard();
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
  await user.click(await screen.findByRole("tab", { name: "Summary" }));
  return { backend, user, clipboard };
}

describe("copying a summary", () => {
  it("puts formatted text and Markdown on the clipboard and confirms it", async () => {
    const { user, clipboard } = await openSummary();

    await user.click(await copyButton());

    expect(await summaryTab().findByText("Copied")).toBeInTheDocument();
    expect(clipboard.held.get("text/plain")).toMatch(/^# Sync, .+\n\n## Decisions\n- Cut travel$/);
    expect(clipboard.held.get("text/html")).toContain("<h3>Decisions</h3><ul><li>Cut travel</li></ul>");
  });

  it("copies the partial line once the meeting goes past the summary", async () => {
    const { user, clipboard } = await openSummary();
    await copyButton();
    emit("transcript:segment", { ...segment(1, 1, "them", 760_000, "One more thing."), endMs: 762_000 });

    await user.click(await copyButton());

    expect(await summaryTab().findByText("Copied")).toBeInTheDocument();
    expect(clipboard.held.get("text/plain")).toContain("Partial summary, up to 00:12:34 into the meeting.");
  });

  it("starts the clipboard write during the click, before the meeting loads", async () => {
    const { user, clipboard } = await openSummary();
    const button = await copyButton();
    const answer = vi.mocked(invoke).getMockImplementation()!;
    let load = () => {};
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      if (command === "get_meeting") await new Promise<void>((resolve) => (load = resolve));
      return answer(command, args);
    });

    await user.click(button);

    expect(clipboard.write).toHaveBeenCalledOnce();
    expect(summaryTab().queryByText("Copied")).not.toBeInTheDocument();
    await act(async () => load());
    expect(await summaryTab().findByText("Copied")).toBeInTheDocument();
  });

  it("ignores a second click while a copy is still running", async () => {
    const { user, clipboard } = await openSummary();
    let finish = () => {};
    clipboard.write.mockImplementation(() => new Promise<void>((resolve) => (finish = resolve)));
    const button = await copyButton();

    await user.click(button);
    await user.click(button);

    expect(clipboard.write).toHaveBeenCalledOnce();
    await act(async () => finish());
    expect(await summaryTab().findByText("Copied")).toBeInTheDocument();
    await user.click(button);
    expect(clipboard.write).toHaveBeenCalledTimes(2);
  });

  it("uses the new title after you rename the meeting", async () => {
    const { user, clipboard } = await openSummary();
    const field = screen.getByLabelText("Meeting title");
    await user.clear(field);
    await user.type(field, "Budget review{Enter}");
    await within(sidebar()).findByRole("button", { name: /Budget review/ });

    await user.click(await copyButton());

    await waitFor(() => expect(clipboard.held.get("text/plain")).toMatch(/^# Budget review, /));
  });

  it("explains a failed copy, without a confirmation or a log entry", async () => {
    const { user, clipboard } = await openSummary();
    clipboard.write.mockRejectedValue(new Error("denied"));
    const logs = (["log", "info", "warn", "error"] as const).map((level) => vi.spyOn(console, level));

    await user.click(await copyButton());

    expect(await summaryTab().findByRole("alert")).toHaveTextContent("Earshot Notes couldn't copy the summary. Try again.");
    expect(summaryTab().queryByText("Copied")).not.toBeInTheDocument();
    for (const log of logs) expect(log).not.toHaveBeenCalled();
  });

  it("explains a copy that fails because the meeting can't be read, then clears the message when a copy works", async () => {
    const { user, clipboard } = await openSummary();
    const button = await copyButton();
    const answer = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      if (command === "get_meeting") throw { kind: "database", message: "the database is locked" };
      return answer(command, args);
    });

    await user.click(button);

    expect(await summaryTab().findByRole("alert")).toHaveTextContent("couldn't copy the summary");
    expect(clipboard.held.size).toBe(0);
    vi.mocked(invoke).mockImplementation(answer);
    await user.click(button);
    expect(await summaryTab().findByText("Copied")).toBeInTheDocument();
    expect(summaryTab().queryByRole("alert")).not.toBeInTheDocument();
  });

  it("reads only the meeting from the core, and sends it nothing", async () => {
    const { user } = await openSummary();
    const button = await copyButton();
    vi.mocked(invoke).mockClear();

    await user.click(button);
    await summaryTab().findByText("Copied");

    expect(vi.mocked(invoke).mock.calls).toEqual([["get_meeting", { id: 1 }]]);
  });

  it("removes the confirmation after two seconds", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { user } = await openSummary();
    await user.click(await copyButton());
    await summaryTab().findByText("Copied");

    act(() => vi.advanceTimersByTime(1_500));
    expect(summaryTab().getByText("Copied")).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(500));

    expect(summaryTab().queryByText("Copied")).not.toBeInTheDocument();
  });

  it("shows no button without a summary", async () => {
    await openSummary(null);

    expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
    expect(summaryTab().queryByRole("button", { name: "Copy" })).not.toBeInTheDocument();
  });

  it("hides the button while a new summary is being written", async () => {
    await openSummary();
    await copyButton();

    emit("summary:progress", { meetingId: 1, stage: "writing" });
    emit("summary:text", { meetingId: 1, text: "- so far" });

    expect(summaryTab().getByText("so far")).toBeInTheDocument();
    expect(summaryTab().queryByRole("button", { name: "Copy" })).not.toBeInTheDocument();
  });
});
