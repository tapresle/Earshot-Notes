import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { seedMeeting } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("App", () => {
  describe("export", () => {
    it("exports one meeting to the file the user picks", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      backend.state.pick = "/Users/me/Documents/design.md";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

      await user.click(await screen.findByRole("button", { name: "Export" }));

      expect(backend.state.dialogs).toEqual(["save 2026-10-03-meeting-1.md"]);
      expect(await screen.findByText("/Users/me/Documents/design.md")).toBeInTheDocument();
      expect(backend.state.savedTo).toBe("/Users/me/Documents/design.md");
    });

    it("does nothing when the save dialog is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "Design sync")]);
      backend.state.pick = null;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Design sync/ }));

      await user.click(await screen.findByRole("button", { name: "Export" }));

      await waitFor(() => expect(backend.state.dialogs).toEqual(["save 2026-10-03-meeting-1.md"]));
      expect(backend.state.savedTo).toBeNull();
      expect(screen.queryByText(/Saved to/)).not.toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("exports all meetings from Settings", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = "/Users/me/Exports";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();
      expect(backend.state.exports).toEqual([{ ids: null, folder: "/Users/me/Exports" }]);
    });

    it("exports every meeting from Settings while a search filters the sidebar", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = "/out";
      const user = userEvent.setup();
      render(<App />);
      await user.type(await screen.findByRole("searchbox", { name: "Search meetings" }), "nothing matches this");
      await within(sidebar()).findByText(/No meetings match/);

      expect(within(sidebar()).queryByRole("button", { name: /Export all/ })).not.toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));
      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();
      expect(backend.state.exports).toEqual([{ ids: null, folder: "/out" }]);
    });

    it("selects meetings with Cmd-click and exports the selection", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      backend.state.pick = "/tmp/out";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /One/ }));

      await user.keyboard("{Meta>}");
      await user.click(within(sidebar()).getByRole("button", { name: /Three/ }));
      await user.keyboard("{/Meta}");

      expect(within(sidebar()).getByText("2 meetings selected")).toBeInTheDocument();
      expect(within(sidebar()).getByRole("button", { name: /^One, .*, selected$/ })).toBeInTheDocument();
      expect(within(sidebar()).getByRole("button", { name: /^Two, [^,]*$/ })).toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Export selected" }));
      expect(await within(sidebar()).findByText(/Exported 2 meetings/)).toBeInTheDocument();
      expect(backend.state.exports[0]?.ids).toEqual([1, 3]);
      expect(screen.getByLabelText("Meeting title")).toHaveValue("One");
    });

    it("selects a range with Shift-click and clears it", async () => {
      fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two"), seedMeeting(3, "Three")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /One/ }));

      await user.keyboard("{Shift>}");
      await user.click(within(sidebar()).getByRole("button", { name: /Three/ }));
      await user.keyboard("{/Shift}");

      expect(within(sidebar()).getByText("3 meetings selected")).toBeInTheDocument();
      await user.click(within(sidebar()).getByRole("button", { name: "Clear" }));
      expect(within(sidebar()).queryByText(/selected/)).not.toBeInTheDocument();
    });

    it("lists meetings that failed to export", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.exportFailures = [{ title: "Two", message: "permission denied" }];
      backend.state.pick = "/locked";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText(/Exported 1 meeting to/)).toBeInTheDocument();
      expect(screen.getByText("Couldn't export 1 meeting:")).toBeInTheDocument();
      expect(screen.getByText("Two: permission denied")).toBeInTheDocument();
    });

    it("says when there are no meetings to export", async () => {
      const backend = fakeBackend();
      backend.state.pick = "/out";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      expect(await screen.findByText("There are no meetings to export yet.")).toBeInTheDocument();
    });

    it("exports nothing when the folder dialog is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = null;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));

      await waitFor(() => expect(screen.getByRole("button", { name: "Export all meetings" })).toBeEnabled());
      expect(backend.state.dialogs).toEqual(["folder"]);
      expect(backend.state.exports).toEqual([]);
      expect(screen.queryByText(/Exported/)).not.toBeInTheDocument();
    });

    it("keeps the last export's result when a later folder dialog is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "One"), seedMeeting(2, "Two")]);
      backend.state.pick = "/out";
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
      await user.click(await screen.findByRole("button", { name: "Export all meetings" }));
      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();

      backend.state.pick = null;
      await user.click(screen.getByRole("button", { name: "Export all meetings" }));

      await waitFor(() => expect(backend.state.dialogs).toEqual(["folder", "folder"]));
      expect(await screen.findByText(/Exported 2 meetings to/)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Export all meetings" })).toBeEnabled();
    });
  });
});
