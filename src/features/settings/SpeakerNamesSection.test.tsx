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
const DETAILS = "Zoom 7.1.9\nAXWindow #zm.meeting.window.main\n  AXTabGroup description=\"Text 1, Video on, active speaker\"\n";

async function openSettings(user: ReturnType<typeof userEvent.setup>) {
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
  return screen.findByRole("checkbox", { name: SETTING });
}

describe("Speaker names setting", () => {
  it("is off by default, marked Beta, and never asks for access while off", async () => {
    const backend = fakeBackend();
    const user = userEvent.setup();

    const setting = await openSettings(user);

    expect(setting).not.toBeChecked();
    expect(within(setting.closest("label")!).getByText("Beta")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Copy Zoom window details" })).not.toBeInTheDocument();
    expect(backend.state.accessibilityAsked).toBe(0);
    expect(vi.mocked(invoke).mock.calls.map(([command]) => command)).not.toContain("zoom_window_details");
  });

  it("asks for Accessibility when you turn it on", async () => {
    const backend = fakeBackend();
    const user = userEvent.setup();
    const setting = await openSettings(user);

    await user.click(setting);

    await waitFor(() => expect(backend.state.zoomSpeakers).toBe(true));
    expect(backend.state.accessibilityAsked).toBe(1);
    expect(setting).toBeChecked();
    expect(screen.queryByText(/isn't allowed to read Zoom/)).not.toBeInTheDocument();
  });

  it("shows Allow while access is denied, and asks again", async () => {
    const backend = fakeBackend();
    backend.state.accessibilityAnswer = false;
    const user = userEvent.setup();
    const setting = await openSettings(user);

    await user.click(setting);
    expect(await screen.findByText(/isn't allowed to read Zoom yet/)).toBeInTheDocument();

    backend.state.accessibilityAnswer = true;
    await user.click(screen.getByRole("button", { name: "Allow" }));

    await waitFor(() => expect(screen.queryByText(/isn't allowed to read Zoom/)).not.toBeInTheDocument());
    expect(backend.state.accessibilityAsked).toBe(2);
  });

  it("opens the Accessibility pane of System Settings", async () => {
    const backend = fakeBackend();
    backend.state.zoomSpeakers = true;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(await screen.findByRole("button", { name: "Open System Settings" }));

    expect(backend.state.openedPanes).toEqual(["accessibility"]);
  });

  it("notices access allowed in System Settings when the window comes back", async () => {
    const backend = fakeBackend();
    backend.state.zoomSpeakers = true;
    const user = userEvent.setup();
    await openSettings(user);
    expect(await screen.findByText(/isn't allowed to read Zoom yet/)).toBeInTheDocument();

    backend.state.accessibilityAllowed = true;
    window.dispatchEvent(new Event("focus"));

    await waitFor(() => expect(screen.queryByText(/isn't allowed to read Zoom/)).not.toBeInTheDocument());
  });

  it("shows the redacted window details before copying them", async () => {
    const backend = fakeBackend();
    backend.state.zoomSpeakers = true;
    backend.state.accessibilityAllowed = true;
    backend.state.zoomWindowDetails = DETAILS;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(await screen.findByRole("button", { name: "Copy Zoom window details" }));
    const dialog = await screen.findByRole("dialog", { name: "Zoom window details" });
    expect(within(dialog).getByLabelText("Zoom window details")).toHaveTextContent("Text 1, Video on, active speaker");
    expect(await navigator.clipboard.readText()).toBe("");

    await user.click(within(dialog).getByRole("button", { name: "Copy" }));

    expect(await within(dialog).findByRole("status")).toHaveTextContent("Copied");
    expect(await navigator.clipboard.readText()).toBe(DETAILS);
  });

  it("explains why there are no window details", async () => {
    const backend = fakeBackend();
    backend.state.zoomSpeakers = true;
    backend.state.accessibilityAllowed = true;
    const user = userEvent.setup();
    await openSettings(user);

    await user.click(await screen.findByRole("button", { name: "Copy Zoom window details" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Zoom isn't open, so open a Zoom meeting and try again.");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
