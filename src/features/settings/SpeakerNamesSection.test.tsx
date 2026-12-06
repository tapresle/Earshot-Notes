import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

beforeEach(resetTauriMocks);

const SETTING = "Name speakers in Zoom calls Beta";
const SLACK_SETTING = "Name speakers in Slack huddles Beta";
const SLACK_DETAILS =
  'Slack 4.53.292\nAXWindow\n  AXCell id="huddle-grid-gridcell-ID1" class="p-huddle_peer_tile"\n';
const DETAILS =
  'Zoom 7.1.9\nAXWindow #zm.meeting.window.main\n  AXTabGroup description="Text 1, Video on, active speaker"\n';

async function openSettings(user: ReturnType<typeof userEvent.setup>) {
  render(<App />);
  await user.click(
    await within(sidebar()).findByRole("button", { name: "Settings" }),
  );
  return screen.findByRole("checkbox", { name: SETTING });
}

describe("Speaker names setting", () => {
  it("is off by default, marked Beta, and never asks for access while off", async () => {
    const backend = fakeBackend();
    const user = userEvent.setup();

    const setting = await openSettings(user);

    expect(setting).not.toBeChecked();
    expect(
      within(setting.closest("label")!).getByText("Beta"),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("checkbox", { name: SLACK_SETTING }),
    ).not.toBeChecked();
    expect(
      screen.queryByRole("button", { name: /window details/ }),
    ).not.toBeInTheDocument();
    expect(backend.state.accessibilityAsked).toBe(0);
    expect(
      vi.mocked(invoke).mock.calls.map(([command]) => command),
    ).not.toContain("call_window_details");
  });

  it("asks for Accessibility when you turn it on", async () => {
    const backend = fakeBackend();
    const user = userEvent.setup();
    const setting = await openSettings(user);

    await user.click(setting);

    await waitFor(() => expect(backend.state.speakerNaming.zoom).toBe(true));
    expect(backend.state.accessibilityAsked).toBe(1);
    expect(setting).toBeChecked();
    expect(
      screen.queryByText(/isn't allowed to read Zoom/),
    ).not.toBeInTheDocument();
  });

  it("shows Allow while access is denied, and asks again", async () => {
    const backend = fakeBackend();
    backend.state.accessibilityAnswer = false;
    const user = userEvent.setup();
    const setting = await openSettings(user);

    await user.click(setting);
    expect(
      await screen.findByText(/isn't allowed to read Zoom yet/),
    ).toBeInTheDocument();

    backend.state.accessibilityAnswer = true;
    await user.click(screen.getByRole("button", { name: "Allow" }));

    await waitFor(() =>
      expect(
        screen.queryByText(/isn't allowed to read Zoom/),
      ).not.toBeInTheDocument(),
    );
    expect(backend.state.accessibilityAsked).toBe(2);
  });

  it("opens the Accessibility pane of System Settings", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(
      await screen.findByRole("button", { name: "Open System Settings" }),
    );

    expect(backend.state.openedPanes).toEqual(["accessibility"]);
  });

  it("notices access allowed in System Settings when the window comes back", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    const user = userEvent.setup();
    await openSettings(user);
    expect(
      await screen.findByText(/isn't allowed to read Zoom yet/),
    ).toBeInTheDocument();

    backend.state.accessibilityAllowed = true;
    window.dispatchEvent(new Event("focus"));

    await waitFor(() =>
      expect(
        screen.queryByText(/isn't allowed to read Zoom/),
      ).not.toBeInTheDocument(),
    );
  });

  it("shows the redacted window details before copying them", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    backend.state.accessibilityAllowed = true;
    backend.state.windowDetails.zoom = DETAILS;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(
      await screen.findByRole("button", { name: "Copy Zoom window details" }),
    );
    const dialog = await screen.findByRole("dialog", {
      name: "Zoom window details",
    });
    expect(
      within(dialog).getByLabelText("Zoom window details"),
    ).toHaveTextContent("Text 1, Video on, active speaker");
    expect(await navigator.clipboard.readText()).toBe("");

    await user.click(within(dialog).getByRole("button", { name: "Copy" }));

    expect(await within(dialog).findByRole("status")).toHaveTextContent(
      "Copied",
    );
    expect(await navigator.clipboard.readText()).toBe(DETAILS);
  });

  it("explains why there are no window details", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    backend.state.accessibilityAllowed = true;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(
      await screen.findByRole("button", { name: "Copy Zoom window details" }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Zoom isn't open, so open a Zoom meeting and try again.",
    );
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("turns on Slack huddles on their own", async () => {
    const backend = fakeBackend();
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(screen.getByRole("checkbox", { name: SLACK_SETTING }));

    await waitFor(() => expect(backend.state.speakerNaming.slack).toBe(true));
    expect(backend.state.speakerNaming.zoom).toBe(false);
    expect(screen.getByRole("checkbox", { name: SETTING })).not.toBeChecked();
    expect(
      await screen.findByRole("button", { name: "Copy Slack window details" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Copy Zoom window details" }),
    ).not.toBeInTheDocument();
  });

  it("names every app that is waiting for access", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming = { zoom: true, slack: true };
    const user = userEvent.setup();
    await openSettings(user);

    expect(
      await screen.findByText(/isn't allowed to read Zoom or Slack yet/),
    ).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Allow" })).toHaveLength(1);

    await user.click(screen.getByRole("button", { name: "Allow" }));

    await waitFor(() =>
      expect(
        screen.queryByText(/isn't allowed to read/),
      ).not.toBeInTheDocument(),
    );
  });

  it("shows the Slack window details in their own dialog", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.slack = true;
    backend.state.accessibilityAllowed = true;
    backend.state.windowDetails.slack = SLACK_DETAILS;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(
      await screen.findByRole("button", { name: "Copy Slack window details" }),
    );

    const dialog = await screen.findByRole("dialog", {
      name: "Slack window details",
    });
    expect(
      within(dialog).getByLabelText("Slack window details"),
    ).toHaveTextContent("huddle-grid-gridcell-ID1");
  });

  it("explains why there are no Slack window details", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.slack = true;
    backend.state.accessibilityAllowed = true;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(
      await screen.findByRole("button", { name: "Copy Slack window details" }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Slack isn't open, so open a Slack huddle and try again.",
    );
  });
});
