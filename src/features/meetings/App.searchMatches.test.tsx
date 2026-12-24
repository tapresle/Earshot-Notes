import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import searchMatches from "../../../src-tauri/tests/fixtures/shared/search-matches.json";
import { MAX_LISTED_MATCHES } from "../../lib/api";
import { type FakeBackend, savedSummary, seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);
afterEach(() => vi.restoreAllMocks());

async function searchFor(query: string) {
  const user = userEvent.setup();
  render(<App />);
  await user.type(within(sidebar()).getByRole("searchbox", { name: "Search meetings" }), query);
  return user;
}

const matchButton = (name: string | RegExp) => within(sidebar()).findByRole("button", { name });

const tab = (name: string) => screen.findByRole("tab", { name });
const notes = () => screen.findByLabelText<HTMLTextAreaElement>("Meeting notes");
const selectedText = (field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd);
const line = async (text: string) => {
  const transcript = screen.getByRole("complementary", { name: "Transcript" });
  return (await within(transcript).findByText(text)).closest("li");
};

function holdBack(backend: FakeBackend, command: string) {
  const { promise, resolve: release } = Promise.withResolvers<void>();
  vi.mocked(invoke).mockImplementation(async (name, args) => {
    if (name === command) await promise;
    return backend.handle(name, args);
  });
  return release;
}

describe("search matches", () => {
  it("shows where a meeting matched, with the words marked", async () => {
    fakeBackend([seedMeeting(1, "Standup")], [segment(1, 1, "them", 0, "The budget is final.")]);
    await searchFor("budg");

    const match = await matchButton("Transcript: The budget is final.");

    expect(within(match).getByText("budget").tagName).toBe("MARK");
    expect(within(match).getByText(/is final/).tagName).not.toBe("MARK");
  });

  it("names notes and summary matches by their tab", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning", "- move the budget"), seedMeeting(2, "Review")]);
    backend.state.summaries.set(2, savedSummary(2, "## Decisions\n- The budget doubles"));
    await searchFor("budget");

    expect(await matchButton("My notes: move the budget")).toBeInTheDocument();
    expect(await matchButton("Summary: The budget doubles")).toBeInTheDocument();
  });

  it("shows markup in a transcript as text", async () => {
    fakeBackend([seedMeeting(1, "Standup")], [segment(1, 1, "them", 0, 'Type <img src="x"> <b>budget</b> here.')]);
    await searchFor("budget");

    const match = await matchButton('Transcript: Type <img src="x"> <b>budget</b> here.');

    expect(match.querySelector("img, b")).toBeNull();
  });

  it("shows only the title when nothing else matches", async () => {
    fakeBackend([seedMeeting(1, "Budget review", "- agenda"), seedMeeting(2, "Planning", "- budget")]);
    await searchFor("budget review");
    await waitFor(() => expect(within(sidebar()).queryByRole("button", { name: /^Planning/ })).not.toBeInTheDocument());
    expect(within(sidebar()).getByRole("button", { name: /^Budget review/ })).toBeInTheDocument();

    expect(within(sidebar()).queryByRole("button", { name: /^(My notes|Summary|Transcript):/ })).not.toBeInTheDocument();
  });

  it("removes the matches when you clear the search", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- move the budget")]);
    const user = await searchFor("budget");
    await matchButton("My notes: move the budget");

    await user.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("button", { name: /^My notes:/ })).not.toBeInTheDocument());
    expect(within(sidebar()).getByRole("button", { name: /^Planning/ })).toBeInTheDocument();
  });

  it("shows the matches of the next page", async () => {
    fakeBackend(Array.from({ length: 55 }, (_, i) => seedMeeting(i + 1, `Sync ${i + 1}`, `- budget ${i + 1}`)));
    const user = await searchFor("budget");
    await matchButton("My notes: budget 1");
    expect(within(sidebar()).queryByRole("button", { name: "My notes: budget 55" })).not.toBeInTheDocument();

    await user.click(await matchButton("Show more meetings"));

    expect(await matchButton("My notes: budget 55")).toBeInTheDocument();
    expect(await matchButton("My notes: budget 1")).toBeInTheDocument();
  });
});

describe("opening a search match", () => {
  const dayLong = [
    segment(1, 1, "them", 0, "Good morning."),
    segment(2, 1, "them", 60_000, "The budget is final."),
    segment(3, 1, "them", 70_000, "Lunch is at noon."),
  ];

  it("opens the meeting and highlights the transcript line", async () => {
    fakeBackend([seedMeeting(1, "Standup")], dayLong);
    const user = await searchFor("budget");

    await user.click(await matchButton(/^Transcript:/));

    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Standup");
    await waitFor(async () => expect(await line("The budget is final.")).toHaveClass("is-cited"));
    expect(await line("The budget is final.")).toHaveFocus();
    expect(await line("Good morning.")).not.toHaveClass("is-cited");
  });

  it("shows the nearest line when the matched line is gone", async () => {
    const segments = [...dayLong];
    fakeBackend([seedMeeting(1, "Standup")], segments);
    const user = await searchFor("budget");
    const match = await matchButton(/^Transcript:/);
    segments.splice(1, 1);

    await user.click(match);

    await waitFor(async () => expect(await line("Lunch is at noon.")).toHaveClass("is-cited"));
  });

  it("opens My notes with the whole line selected", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- agenda\n- **Budget** moves\n- lunch")]);
    const user = await searchFor("budget");

    await user.click(await matchButton("My notes: Budget moves"));

    const field = await notes();
    await waitFor(() => expect(selectedText(field)).toBe("- **Budget** moves"));
    expect(field).toHaveFocus();
    expect(await tab("My notes")).toHaveAttribute("aria-selected", "true");
  });

  it("selects the line before the notes take the focus, so WebKit scrolls to it", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- agenda\n- budget")]);
    const user = await searchFor("budget");
    const selectedAtFocus: string[] = [];
    vi.spyOn(HTMLTextAreaElement.prototype, "focus").mockImplementation(function (this: HTMLTextAreaElement) {
      selectedAtFocus.push(selectedText(this));
    });

    await user.click(await matchButton(/^My notes:/));
    await notes();

    await waitFor(() => expect(selectedAtFocus).toEqual(["- budget"]));
  });

  it("takes the focus from the search field, because WebKit does not focus a clicked button", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- budget")]);
    await searchFor("budget");
    const match = await matchButton(/^My notes:/);
    expect(within(sidebar()).getByRole("searchbox", { name: "Search meetings" })).toHaveFocus();

    fireEvent.click(match);

    const field = await notes();
    await waitFor(() => expect(field).toHaveFocus());
    expect(selectedText(field)).toBe("- budget");
  });

  it("highlights the same transcript line again on a second press", async () => {
    fakeBackend([seedMeeting(1, "Standup")], dayLong);
    const user = await searchFor("budget");

    for (let press = 0; press < 2; press++) {
      await user.click(await matchButton(/^Transcript:/));
      await waitFor(async () => expect(await line("The budget is final.")).toHaveFocus());
    }
  });

  it("keeps a match in the open meeting when another meeting was still opening", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning", "- budget"), seedMeeting(2, "Retro")]);
    const user = await searchFor("budget");
    await user.click(await matchButton(/^My notes:/));
    await notes();
    const release = holdBack(backend, "get_meeting");
    emit("meeting:open", { meetingId: 2 });

    await user.click(await matchButton(/^My notes:/));
    release();
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(screen.getByLabelText("Meeting title")).toHaveValue("Planning");
  });

  it("stops following a recording at the match until you jump to the latest line", async () => {
    const scrolled = vi.fn();
    HTMLElement.prototype.scrollIntoView = scrolled;
    try {
      const backend = fakeBackend([seedMeeting(1, "Standup")], dayLong);
      backend.state.recording = 1;
      const user = await searchFor("budget");
      await user.click(await matchButton(/^Transcript:/));
      await waitFor(async () => expect(await line("The budget is final.")).toHaveFocus());
      expect(scrolled).toHaveBeenLastCalledWith({ block: "center" });

      const pane = screen.getByRole("complementary", { name: "Transcript" });
      Object.defineProperties(pane, { scrollHeight: { value: 2000 }, clientHeight: { value: 500 } });
      fireEvent.scroll(pane, { target: { scrollTop: 700 } });
      scrolled.mockClear();
      emit("transcript:segment", segment(4, 1, "them", 80_000, "One more thing."));
      await line("One more thing.");
      expect(scrolled).not.toHaveBeenCalled();

      await user.click(screen.getByRole("button", { name: "Jump to latest" }));
      expect(scrolled).toHaveBeenLastCalledWith({ block: "end" });
    } finally {
      delete (HTMLElement.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    }
  });

  it("opens the Summary tab", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning")]);
    backend.state.summaries.set(1, savedSummary(1, "- The budget doubles"));
    const user = await searchFor("budget");

    await user.click(await matchButton(/^Summary:/));

    expect(await tab("Summary")).toHaveAttribute("aria-selected", "true");
  });

  it("moves an open meeting from another tab to the match, each time", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- agenda\n- budget")]);
    const user = await searchFor("budget");

    for (let press = 0; press < 2; press++) {
      await user.click(await matchButton(/^My notes:/));
      const field = await notes();
      await waitFor(() => expect(selectedText(field)).toBe("- budget"));
      expect(await tab("My notes")).toHaveAttribute("aria-selected", "true");
      await user.click(await tab("Chat"));
      expect(await tab("Chat")).toHaveAttribute("aria-selected", "true");
    }
  });

  it("opens at the start again from the title", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning", "- agenda"), seedMeeting(2, "Retro", "- budget")]);
    backend.state.summaries.set(1, savedSummary(1, "- The budget doubles"));
    const user = await searchFor("budget");
    await user.click(await matchButton(/^Summary:/));
    await tab("Summary");

    await user.click(within(sidebar()).getByRole("button", { name: /^Retro/ }));
    await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Retro"));
    await user.click(within(sidebar()).getByRole("button", { name: /^Planning/ }));
    await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Planning"));

    expect(await tab("My notes")).toHaveAttribute("aria-selected", "true");
  });

  it("keeps the meeting you open next while a match loads", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning", "- budget"), seedMeeting(2, "Retro", "- budget\n- agenda")]);
    const user = await searchFor("budget");
    await within(sidebar()).findAllByRole("button", { name: "My notes: budget" });
    const release = holdBack(backend, "get_meeting");
    const [planning] = within(sidebar()).getAllByRole("button", { name: "My notes: budget" });
    await user.click(planning!);

    await user.click(within(sidebar()).getByRole("button", { name: /^Retro/ }));
    release();

    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Retro");
    expect(selectedText(await notes())).toBe("");
  });

  it("does not take what you type while the notes load", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning", "- budget")]);
    const user = await searchFor("budget");
    const release = holdBack(backend, "get_meeting");
    await user.click(await matchButton(/^My notes:/));

    const search = within(sidebar()).getByRole("searchbox", { name: "Search meetings" });
    await user.click(search);
    release();
    const field = await notes();
    await user.keyboard("s");

    expect(search).toHaveValue("budgets");
    expect(field).toHaveValue("- budget");
  });

  it("does not take the focus from your notes while the transcript loads", async () => {
    const backend = fakeBackend([seedMeeting(1, "Standup")], dayLong);
    const user = await searchFor("budget");
    const release = holdBack(backend, "list_transcript");
    await user.click(await matchButton(/^Transcript:/));

    await user.click(await notes());
    release();

    await waitFor(async () => expect(await line("The budget is final.")).toHaveClass("is-cited"));
    expect(await notes()).toHaveFocus();
  });

  it("shows a match one time, not again when new lines arrive", async () => {
    fakeBackend([seedMeeting(1, "Standup")], dayLong);
    const user = await searchFor("budget");
    await user.click(await matchButton(/^Transcript:/));
    await waitFor(async () => expect(await line("The budget is final.")).toHaveFocus());

    await user.click(await notes());
    emit("transcript:segment", segment(4, 1, "them", 80_000, "One more thing."));

    await line("One more thing.");
    expect(await notes()).toHaveFocus();
  });

  it("leaves Settings", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- budget")]);
    const user = await searchFor("budget");
    await user.click(await matchButton("Settings"));
    await screen.findByRole("heading", { level: 1, name: "Settings" });

    await user.click(await matchButton(/^My notes:/));

    const field = await notes();
    await waitFor(() => expect(selectedText(field)).toBe("- budget"));
  });
});

describe("more search matches", () => {
  const places = () =>
    within(sidebar())
      .queryAllByRole("button", { name: /^(My notes|Summary|Transcript):/ })
      .map((button) => button.textContent);

  const three = () =>
    fakeBackend(
      [seedMeeting(1, "Planning", "- budget notes")],
      [segment(1, 1, "them", 0, "First budget."), segment(2, 1, "them", 1000, "Second budget.")],
    );

  it("opens the other matches under the first one, and closes them", async () => {
    three();
    const user = await searchFor("budget");
    const more = await matchButton("2 more matches");
    expect(places()).toEqual(["My notes: budget notes"]);
    expect(more).toHaveAttribute("aria-expanded", "false");

    await user.click(more);

    const fewer = await matchButton("Show fewer matches");
    expect(fewer).toHaveAttribute("aria-expanded", "true");
    expect(places()).toEqual(["My notes: budget notes", "Transcript: First budget.", "Transcript: Second budget."]);

    await user.click(fewer);

    expect(places()).toEqual(["My notes: budget notes"]);
    expect(await matchButton("2 more matches")).toBeInTheDocument();
  });

  it("opens the meeting at one of the other matches", async () => {
    three();
    const user = await searchFor("budget");
    await user.click(await matchButton("2 more matches"));

    await user.click(await matchButton("Transcript: Second budget."));

    await waitFor(async () => expect(await line("Second budget.")).toHaveClass("is-cited"));
  });

  it("has no button for a single match", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- budget")]);
    await searchFor("budget");
    await matchButton("My notes: budget");

    expect(within(sidebar()).queryByRole("button", { name: /more match/ })).not.toBeInTheDocument();
  });

  it("counts one other match in the singular", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- budget\n- budget two")]);
    await searchFor("budget");

    expect(await matchButton("1 more match")).toBeInTheDocument();
  });

  it("shows at most 50 matches and says how to see fewer", async () => {
    fakeBackend(
      [seedMeeting(1, "Planning")],
      Array.from({ length: 60 }, (_, i) => segment(i + 1, 1, "them", i * 1000, `budget ${i + 1}`)),
    );
    const user = await searchFor("budget");
    const more = await matchButton("59 more matches");
    expect(places()).toHaveLength(1);

    await user.click(more);

    await matchButton("Show fewer matches");
    expect(places()).toHaveLength(50);
    expect(within(sidebar()).getByText("These are the first 50 of 60 matches. Add a word to find fewer.")).toBeInTheDocument();
  });

  it("lists as many matches as the core sends", () => {
    expect(MAX_LISTED_MATCHES).toBe(searchMatches.maxListed);
  });

  it("does not say that matches are left out when lines are gone since the search", async () => {
    const segments = [1, 2, 3].map((id) => segment(id, 1, "them", id * 1000, `budget ${id}`));
    fakeBackend([seedMeeting(1, "Planning")], segments);
    const user = await searchFor("budget");
    const more = await matchButton("2 more matches");
    segments.pop();

    await user.click(more);

    await matchButton("Show fewer matches");
    expect(places()).toHaveLength(2);
    expect(within(sidebar()).queryByText(/Add a word/)).not.toBeInTheDocument();
  });

  it("says when every match is gone since the search", async () => {
    const segments = [1, 2].map((id) => segment(id, 1, "them", id * 1000, `budget ${id}`));
    fakeBackend([seedMeeting(1, "Planning")], segments);
    const user = await searchFor("budget");
    const more = await matchButton("1 more match");
    segments.length = 0;

    await user.click(more);

    expect(await within(sidebar()).findByText("These matches are no longer in the meeting.")).toBeInTheDocument();
  });

  it("describes each match and its button with the title of its meeting", async () => {
    three();
    await searchFor("budget");

    expect(await matchButton(/^My notes:/)).toHaveAccessibleDescription("Planning");
    expect(await matchButton("2 more matches")).toHaveAccessibleDescription("Planning");
  });

  it("says when the other matches can't load, and tries again", async () => {
    const backend = three();
    backend.state.matchesError = { kind: "internal", message: "the disk is full" };
    const user = await searchFor("budget");
    await user.click(await matchButton("2 more matches"));

    expect(await within(sidebar()).findByRole("alert")).toHaveTextContent("Couldn't load the matches. The app couldn't read or write your meetings.");
    expect(places()).toEqual(["My notes: budget notes"]);

    backend.state.matchesError = null;
    await user.click(await matchButton("2 more matches"));

    await matchButton("Show fewer matches");
    expect(places()).toHaveLength(3);
    expect(within(sidebar()).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("closes the other matches when the search changes", async () => {
    three();
    const user = await searchFor("budget");
    await user.click(await matchButton("2 more matches"));
    await matchButton("Show fewer matches");

    await user.type(within(sidebar()).getByRole("searchbox", { name: "Search meetings" }), " first");

    await waitFor(() => expect(places()).toEqual(["Transcript: First budget."]));
    expect(await matchButton("2 more matches")).toBeInTheDocument();
  });
});

describe("selecting meetings during a search", () => {
  const two = () => fakeBackend([seedMeeting(1, "Planning", "- budget one"), seedMeeting(2, "Retro", "- budget two")]);

  it("selects several meetings from their matches, without opening them", async () => {
    const backend = two();
    const user = await searchFor("budget");
    await user.click(await matchButton("My notes: budget one"));
    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Planning");

    await user.keyboard("{Meta>}");
    await user.click(await matchButton("My notes: budget two"));
    await user.keyboard("{/Meta}");

    expect(await matchButton(/^Retro, .*selected/)).toBeInTheDocument();
    expect(screen.getByLabelText("Meeting title")).toHaveValue("Planning");
    backend.state.pick = "/tmp/export";
    await user.click(await matchButton("Export selected"));
    await waitFor(() => expect(backend.state.exports[0]?.ids?.toSorted()).toEqual([1, 2]));
  });

  it("selects a range with Shift-click on a match", async () => {
    fakeBackend([1, 2, 3].map((id) => seedMeeting(id, `Sync ${id}`, `- budget ${id}`)));
    const user = await searchFor("budget");
    await user.click(await matchButton("My notes: budget 1"));

    await user.keyboard("{Shift>}");
    await user.click(await matchButton("My notes: budget 3"));
    await user.keyboard("{/Shift}");

    for (const id of [1, 2, 3]) expect(await matchButton(new RegExp(`^Sync ${id}, .*selected`))).toBeInTheDocument();
  });

  it("opens the meeting's menu from a match with the keyboard", async () => {
    two();
    await searchFor("budget");

    fireEvent.keyDown(await matchButton("My notes: budget two"), { key: "F10", shiftKey: true });

    expect(await screen.findByRole("menu", { name: "Retro" })).toBeInTheDocument();
  });

  it("opens the meeting's menu from a match", async () => {
    two();
    const user = await searchFor("budget");

    await user.pointer({ keys: "[MouseRight]", target: await matchButton("My notes: budget two") });

    const menu = await screen.findByRole("menu", { name: "Retro" });
    expect(within(menu).getByRole("menuitem", { name: "Export" })).toBeInTheDocument();
    expect(screen.queryByLabelText("Meeting title")).not.toBeInTheDocument();
  });
});
