import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import type { MeetingDetail } from "../../lib/api";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";
import { nth } from "../../testing/nth";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("App", () => {
  it("shows the first-meeting empty state when there are no meetings", async () => {
    fakeBackend();
    render(<App />);

    expect(await screen.findByRole("heading", { name: "Start your first meeting" })).toBeInTheDocument();
    expect(within(sidebar()).getByText("Your meetings appear here.")).toBeInTheDocument();
  });

  it("creates a meeting and opens it", async () => {
    fakeBackend();
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "New meeting" }));

    expect(await screen.findByLabelText("Meeting title")).toHaveValue("Untitled meeting");
    expect(within(sidebar()).getByRole("button", { name: /Untitled meeting/, current: "page" })).toBeInTheDocument();
  });

  describe("meeting menu", () => {
    const item = (title: string) => within(sidebar()).getByRole("button", { name: new RegExp(`^${title},`) });
    const rightClick = (user: ReturnType<typeof userEvent.setup>, target: Element) =>
      user.pointer({ keys: "[MouseRight]", target });
    const menuItems = () => within(screen.getByRole("menu")).getAllByRole("menuitem").map((m) => m.textContent);

    async function start(seed: MeetingDetail[]) {
      const backend = fakeBackend(seed);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: new RegExp(`^${nth(seed, 0).title},`) });
      return { backend, user };
    }

    it("offers export and delete for one meeting instead of the webview's menu", async () => {
      const { user } = await start([seedMeeting(1, "Design sync")]);
      const meeting = item("Design sync");

      const shown = fireEvent.contextMenu(meeting);

      expect(shown).toBe(false);
      expect(screen.getByRole("menu", { name: "Design sync" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Export", "Delete"]);
      expect(screen.getByRole("menuitem", { name: "Export" })).toHaveFocus();
      await user.keyboard("{Escape}");
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(meeting).toHaveFocus();
    });

    it("exports a meeting to the file you pick, as its Export button does", async () => {
      const { backend, user } = await start([seedMeeting(1, "Design sync")]);
      backend.state.pick = "/Users/me/Documents/design.md";
      await rightClick(user, item("Design sync"));

      await user.click(screen.getByRole("menuitem", { name: "Export" }));

      expect(backend.state.dialogs).toEqual(["save 2026-10-03-meeting-1.md"]);
      expect(await within(sidebar()).findByText("/Users/me/Documents/design.md")).toBeInTheDocument();
      expect(backend.state.savedTo).toBe("/Users/me/Documents/design.md");
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(item("Design sync")).toHaveFocus();
    });

    it("deletes a meeting that isn't open after you confirm, and keeps the open one", async () => {
      const { backend, user } = await start([seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")]);
      await user.click(item("Design sync"));
      await rightClick(user, item("Retro"));

      await user.click(screen.getByRole("menuitem", { name: "Delete" }));
      const dialog = screen.getByRole("dialog", { name: "Delete “Retro”?" });
      expect(within(dialog).getByRole("button", { name: "Cancel" })).toHaveFocus();
      await user.click(within(dialog).getByRole("button", { name: "Delete meeting" }));

      await waitFor(() => expect(backend.has(2)).toBe(false));
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(within(sidebar()).queryByRole("button", { name: /^Retro,/ })).not.toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Design sync");
    });

    it("keeps the meeting when you cancel the delete", async () => {
      const { backend, user } = await start([seedMeeting(1, "Design sync")]);
      await rightClick(user, item("Design sync"));
      await user.click(screen.getByRole("menuitem", { name: "Delete" }));

      await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(backend.has(1)).toBe(true);
      expect(item("Design sync")).toBeInTheDocument();
    });

    it("only exports a multi-selection, to the folder you pick", async () => {
      const { backend, user } = await start([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      backend.state.pick = "/tmp/out";
      await user.click(item("One"));
      await user.keyboard("{Meta>}");
      await user.click(item("Three"));
      await user.keyboard("{/Meta}");

      await rightClick(user, item("Three"));

      expect(screen.getByRole("menu", { name: "2 selected meetings" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Export 2 meetings"]);
      await user.click(screen.getByRole("menuitem", { name: "Export 2 meetings" }));
      expect(await within(sidebar()).findByText(/Exported 2 meetings/)).toBeInTheDocument();
      expect(backend.state.exports[0]?.ids).toEqual([1, 3]);
    });

    it("acts on one meeting when you right-click outside the selection", async () => {
      const { user } = await start([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      await user.click(item("One"));
      await user.keyboard("{Meta>}");
      await user.click(item("Three"));
      await user.keyboard("{/Meta}");

      await rightClick(user, item("Two"));

      expect(screen.getByRole("menu", { name: "Two" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Export", "Delete"]);
    });

    it("takes a deleted meeting out of a multi-selection", async () => {
      const { backend, user } = await start([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      await user.click(item("One"));
      await user.keyboard("{Meta>}");
      await user.click(item("Two"));
      await user.click(item("Three"));
      await user.keyboard("{/Meta}");
      await user.click(await within(screen.getByRole("main")).findByRole("button", { name: /^Delete/ }));

      await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete meeting" }));
      await waitFor(() => expect(backend.has(1)).toBe(false));
      await rightClick(user, item("Three"));

      expect(screen.getByRole("menu", { name: "2 selected meetings" })).toBeInTheDocument();
    });

    it("opens from the keyboard and moves with the arrow keys", async () => {
      const { user } = await start([seedMeeting(1, "Design sync")]);
      item("Design sync").focus();

      await user.keyboard("{Shift>}{F10}{/Shift}");

      expect(screen.getByRole("menuitem", { name: "Export" })).toHaveFocus();
      await user.keyboard("{ArrowDown}");
      expect(screen.getByRole("menuitem", { name: "Delete" })).toHaveFocus();
      await user.keyboard("{ArrowDown}");
      expect(screen.getByRole("menuitem", { name: "Export" })).toHaveFocus();
      await user.keyboard("{ArrowUp}{Enter}");
      expect(screen.getByRole("dialog", { name: "Delete “Design sync”?" })).toBeInTheDocument();
    });

    it("closes when you click elsewhere", async () => {
      const { user } = await start([seedMeeting(1, "Design sync")]);
      await rightClick(user, item("Design sync"));

      await user.click(screen.getByRole("button", { name: "New meeting" }));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });
  });

  it("renames a meeting and updates the sidebar", async () => {
    fakeBackend([seedMeeting(1, "Untitled meeting")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Untitled meeting/ }));

    const title = await screen.findByLabelText("Meeting title");
    await user.clear(title);
    await user.type(title, "Quarterly planning{Enter}");

    expect(await within(sidebar()).findByRole("button", { name: /Quarterly planning/ })).toBeInTheDocument();
  });

  it("deletes a meeting only after confirmation", async () => {
    const meetings = fakeBackend([seedMeeting(1, "Old sync")]);
    const user = userEvent.setup();
    render(<App />);
    await user.click(await within(sidebar()).findByRole("button", { name: /Old sync/ }));

    await user.click(await screen.findByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(meetings.has(1)).toBe(true);

    await user.click(screen.getByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Delete meeting" }));

    await waitFor(() => expect(meetings.has(1)).toBe(false));
    expect(within(sidebar()).queryByRole("button", { name: /Old sync/ })).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Start your first meeting" })).toBeInTheDocument();
  });

  it("shows an error with a retry when meetings fail to load", async () => {
    const backend = fakeBackend([seedMeeting(1, "Recovered")]);
    let failed = false;
    vi.mocked(invoke).mockImplementation((command, args) => {
      if (command !== "list_meetings" || failed) return backend.handle(command, args);
      failed = true;
      return Promise.reject({ kind: "internal", message: "disk I/O error" });
    });
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("The app couldn't read or write your meetings.");
    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(await within(sidebar()).findByRole("button", { name: /Recovered/ })).toBeInTheDocument();
  });

  describe("search", () => {
    function searchBox() {
      return within(sidebar()).getByRole("searchbox", { name: "Search meetings" });
    }

    it("finds meetings by title, notes, or transcript", async () => {
      fakeBackend(
        [seedMeeting(1, "Budget review"), seedMeeting(2, "Planning", "- move the budget"), seedMeeting(3, "Standup"), seedMeeting(4, "Retro")],
        [segment(1, 3, "them", 0, "The budget is final.")],
      );
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Retro/ });

      await user.type(searchBox(), "budg");

      await waitFor(() => expect(within(sidebar()).queryByRole("button", { name: /Retro/ })).not.toBeInTheDocument());
      for (const title of ["Budget review", "Planning", "Standup"]) {
        expect(within(sidebar()).getByRole("button", { name: new RegExp(title) })).toBeInTheDocument();
      }
    });

    it("waits for typing to pause before searching", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Design sync/ });

      await user.type(searchBox(), "design");

      await waitFor(() => expect(backend.state.queries).toContain("design"));
      expect(backend.state.queries).toEqual([null, "design"]);
    });

    it("says when nothing matches, and clears with Escape", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Design sync/ });

      await user.type(searchBox(), "zebra");

      expect(await within(sidebar()).findByText("No meetings match “zebra”.")).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Pick a meeting" })).toBeInTheDocument();

      await user.keyboard("{Escape}");

      expect(searchBox()).toHaveValue("");
      expect(await within(sidebar()).findByRole("button", { name: /Design sync/ })).toBeInTheDocument();
    });

    it("pages through search results", async () => {
      const backend = fakeBackend([
        ...Array.from({ length: 55 }, (_, i) => seedMeeting(i + 1, `Sync ${i + 1}`)),
        seedMeeting(100, "Other"),
      ]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /^Sync 1,/ });

      await user.type(searchBox(), "sync");
      await waitFor(() => expect(backend.state.queries).toContain("sync"));
      await user.click(await within(sidebar()).findByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("button", { name: /^Sync 55,/ })).toBeInTheDocument();
      expect(within(sidebar()).queryByRole("button", { name: /Other/ })).not.toBeInTheDocument();
      expect(backend.state.queries[backend.state.queries.length - 1]).toBe("sync");
    });

    it("clears the search when you create a meeting", async () => {
      fakeBackend([seedMeeting(1, "Design sync")]);
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /Design sync/ });
      await user.type(searchBox(), "zebra");
      await within(sidebar()).findByText("No meetings match “zebra”.");

      await user.click(screen.getByRole("button", { name: "New meeting" }));

      expect(searchBox()).toHaveValue("");
      expect(await within(sidebar()).findByRole("button", { name: /Untitled meeting/, current: "page" })).toBeInTheDocument();
      expect(await within(sidebar()).findByRole("button", { name: /Design sync/ })).toBeInTheDocument();
    });
  });

  describe("paging", () => {
    const many = () => Array.from({ length: 60 }, (_, i) => seedMeeting(i + 1, `Meeting ${i + 1}`));
    const listed = () => within(sidebar()).queryAllByRole("button", { name: /^Meeting \d+,/ });

    it("loads the newest page first and the rest on request", async () => {
      fakeBackend(many());
      const user = userEvent.setup();
      render(<App />);

      expect(await within(sidebar()).findByRole("button", { name: /^Meeting 1,/ })).toBeInTheDocument();
      expect(listed()).toHaveLength(50);
      expect(within(sidebar()).queryByRole("button", { name: /^Meeting 51,/ })).not.toBeInTheDocument();

      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("button", { name: /^Meeting 60,/ })).toBeInTheDocument();
      expect(listed()).toHaveLength(60);
      expect(within(sidebar()).queryByRole("button", { name: "Show more meetings" })).not.toBeInTheDocument();
    });

    it("doesn't offer more when every meeting fits on one page", async () => {
      fakeBackend([seedMeeting(1, "Only one")]);
      render(<App />);

      expect(await within(sidebar()).findByRole("button", { name: /Only one/ })).toBeInTheDocument();
      expect(within(sidebar()).queryByRole("button", { name: "Show more meetings" })).not.toBeInTheDocument();
    });

    it("keeps the loaded meetings and offers a retry when the next page fails", async () => {
      const backend = fakeBackend(many());
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /^Meeting 1,/ });
      backend.state.listError = { kind: "internal", message: "disk I/O error" };

      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("alert")).toHaveTextContent(
        "Couldn't load more meetings. The app couldn't read or write your meetings.",
      );
      expect(listed()).toHaveLength(50);

      backend.state.listError = null;
      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      expect(await within(sidebar()).findByRole("button", { name: /^Meeting 60,/ })).toBeInTheDocument();
      expect(within(sidebar()).queryByRole("alert")).not.toBeInTheDocument();
    });

    it("keeps a new meeting at the top while paging", async () => {
      fakeBackend(many());
      const user = userEvent.setup();
      render(<App />);
      await within(sidebar()).findByRole("button", { name: /^Meeting 1,/ });

      await user.click(screen.getByRole("button", { name: "New meeting" }));
      await screen.findByLabelText("Meeting title");
      await user.click(within(sidebar()).getByRole("button", { name: "Show more meetings" }));

      await within(sidebar()).findByRole("button", { name: /^Meeting 60,/ });
      const titles = within(sidebar())
        .getAllByRole("button", { name: /^(Meeting \d+|Untitled meeting),/ })
        .map((item) => item.querySelector(".meeting-title")?.textContent);
      expect(titles[0]).toBe("Untitled meeting");
      expect(titles).toHaveLength(61);
      expect(new Set(titles).size).toBe(61);
    });
  });

  it("explains when an opened meeting no longer exists", async () => {
    const meetings = fakeBackend([seedMeeting(1, "Vanishing")]);
    const user = userEvent.setup();
    render(<App />);
    const item = await within(sidebar()).findByRole("button", { name: /Vanishing/ });
    meetings.delete(1);

    await user.click(item);

    expect(await screen.findByRole("alert")).toHaveTextContent("That meeting no longer exists.");
  });

  describe("voice groups note", () => {
    async function open(meeting: MeetingDetail) {
      fakeBackend([meeting]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: new RegExp(`^${meeting.title},`) }));
      return screen.findByLabelText("Meeting title");
    }

    it("shows why the speakers of a meeting weren't grouped", async () => {
      await open({ ...seedMeeting(1, "Design sync"), voiceGroupsError: "the voice model isn't downloaded" });

      expect(
        screen.getByText(
          "Speakers weren't grouped by voice, because the voice model isn't downloaded. The transcript keeps the names from the call.",
        ),
      ).toBeInTheDocument();
    });

    it("shows a failure as it happens and clears it after a grouping", async () => {
      await open(seedMeeting(1, "Design sync"));
      expect(screen.queryByText(/weren't grouped by voice/)).not.toBeInTheDocument();

      emit("voice:groups", { meetingId: 2, error: "the voice model isn't downloaded" });
      expect(screen.queryByText(/weren't grouped by voice/)).not.toBeInTheDocument();

      emit("voice:groups", { meetingId: 1, error: "the voice model isn't downloaded" });
      expect(screen.getByText(/weren't grouped by voice/)).toBeInTheDocument();

      emit("voice:groups", { meetingId: 1, error: null });
      expect(screen.queryByText(/weren't grouped by voice/)).not.toBeInTheDocument();
    });
  });
});
