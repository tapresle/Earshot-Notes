import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const SETTING = "Group speakers by voice";
const ZOOM = "Name speakers in Zoom calls";
const SLACK = "Name speakers in Slack huddles";

async function showSettings() {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));
  await screen.findByRole("checkbox", { name: ZOOM });
  return user;
}

async function openSettings() {
  const user = await showSettings();
  return { user, setting: await screen.findByRole("checkbox", { name: SETTING }) };
}

async function finishPendingRequests() {
  await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
}

describe("Group speakers by voice setting", () => {
  it("doesn't show while neither Zoom nor Slack names speakers", async () => {
    fakeBackend();
    await showSettings();
    await finishPendingRequests();

    expect(screen.queryByRole("checkbox", { name: SETTING })).not.toBeInTheDocument();
    expect(screen.queryByText(/Puts the lines that Zoom or Slack couldn't name into groups/)).not.toBeInTheDocument();
  });

  it.each([
    ["Zoom", "zoom"],
    ["Slack", "slack"],
  ] as const)("shows when %s alone names speakers", async (_name, app) => {
    const backend = fakeBackend();
    backend.state.speakerNaming[app] = true;
    const { setting } = await openSettings();

    expect(setting).toBeEnabled();
    expect(setting).not.toBeChecked();
  });

  it("shows no Beta label on any speaker setting", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    await openSettings();

    const section = screen.getByRole("region", { name: "Speaker names" });
    expect(within(section).getByRole("checkbox", { name: ZOOM })).toBeInTheDocument();
    expect(within(section).getByRole("checkbox", { name: SLACK })).toBeInTheDocument();
    expect(within(section).getByRole("checkbox", { name: SETTING })).toBeInTheDocument();
    expect(within(section).queryByText(/beta/i)).not.toBeInTheDocument();
  });

  it("appears and disappears as you turn Slack names on and off", async () => {
    const backend = fakeBackend();
    const user = await showSettings();

    await user.click(screen.getByRole("checkbox", { name: SLACK }));

    expect(await screen.findByRole("checkbox", { name: SETTING })).toBeEnabled();

    await user.click(screen.getByRole("checkbox", { name: SLACK }));

    await waitFor(() => expect(screen.queryByRole("checkbox", { name: SETTING })).not.toBeInTheDocument());
    expect(backend.state.groupSpeakers).toBe(false);
  });

  it("starts the voice model download when you turn it on", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    const { user, setting } = await openSettings();

    await user.click(setting);

    await waitFor(() => expect(backend.state.groupSpeakers).toBe(true));
    expect(backend.state.voiceModelDownloading).toBe(true);
    expect(await screen.findByRole("progressbar", { name: "Downloading the voice model" })).toBeInTheDocument();
  });

  it("doesn't download again when the model is installed", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    backend.state.voiceModelInstalled = true;
    const { user, setting } = await openSettings();

    await user.click(setting);

    await waitFor(() => expect(setting).toBeChecked());
    expect(vi.mocked(invoke).mock.calls.map(([command]) => command)).not.toContain("download_voice_model");
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("offers the download again after a failed download", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    backend.state.groupSpeakers = true;
    await openSettings();
    backend.state.voiceModelDownloading = false;

    emit("voice:download-failed", { modelId: "campplus-en-voxceleb-16k", message: "the download stopped", cancelled: false });

    expect(await screen.findByRole("alert")).toHaveTextContent("The download stopped.");
    expect(await screen.findByRole("button", { name: "Download the voice model (30 MB)" })).toBeInTheDocument();
    expect(screen.getByText("Speakers aren't grouped until the voice model is downloaded.")).toBeInTheDocument();
  });

  it("turns off when you turn off the last call app that names speakers", async () => {
    const backend = fakeBackend();
    backend.state.speakerNaming.zoom = true;
    backend.state.groupSpeakers = true;
    backend.state.voiceModelInstalled = true;
    const { user, setting } = await openSettings();
    expect(setting).toBeChecked();

    await user.click(screen.getByRole("checkbox", { name: ZOOM }));

    await waitFor(() => expect(screen.queryByRole("checkbox", { name: SETTING })).not.toBeInTheDocument());
    expect(backend.state.groupSpeakers).toBe(false);

    await user.click(screen.getByRole("checkbox", { name: ZOOM }));

    expect(await screen.findByRole("checkbox", { name: SETTING })).not.toBeChecked();
  });
});
