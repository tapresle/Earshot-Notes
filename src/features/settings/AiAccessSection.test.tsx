import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import type { AiAccess } from "../../lib/api";
import { FAKE_AI_SETUP } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks } from "../../testing/appSetup";
import { AiAccessSection } from "./AiAccessSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const ON: AiAccess = { state: "on", setup: FAKE_AI_SETUP };

async function open(access: AiAccess = { state: "off" }) {
  const backend = fakeBackend();
  backend.state.aiAccess = access;
  const user = userEvent.setup();
  render(<AiAccessSection />);
  const option = await screen.findByRole("checkbox", { name: "Let AI apps read your meetings" });
  return { backend, user, option };
}

it("is off by default, warns you, and shows no setup options", async () => {
  const { option } = await open();

  expect(option).not.toBeChecked();
  expect(screen.getByText(/may send what they read to their own AI provider/)).toBeInTheDocument();
  expect(screen.getByText(/any program on this Mac that connects through MCP can read your meetings, not only the apps that you set up/)).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});

it("shows the setup options after macOS confirms who you are, and hides them when you turn it off", async () => {
  const { backend, user, option } = await open();

  await user.click(option);
  expect(await screen.findByRole("button", { name: "Copy setup prompt" })).toBeInTheDocument();
  expect(option).toBeChecked();
  await user.click(option);

  await waitFor(() => expect(screen.queryByRole("button")).not.toBeInTheDocument());
  expect(option).not.toBeChecked();
  expect(backend.state.aiAccess).toEqual({ state: "off" });
});

it("stays off when you cancel the macOS prompt", async () => {
  const { backend, user, option } = await open();
  backend.state.ownerConfirms = false;

  await user.click(option);

  await waitFor(() => expect(option).toBeEnabled());
  expect(option).not.toBeChecked();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

it("stays off and says why when macOS can't check who you are", async () => {
  const { backend, user, option } = await open();
  backend.state.aiAccessError = { kind: "unavailable", message: "set a password for your Mac account" };

  await user.click(option);

  expect(await screen.findByRole("alert")).toHaveTextContent("Set a password for your Mac account.");
  expect(option).not.toBeChecked();
});

it.each([
  ["Copy setup prompt", FAKE_AI_SETUP.prompt],
  ["Copy program", FAKE_AI_SETUP.program],
  ["Copy argument", FAKE_AI_SETUP.argument],
  ["Copy JSON configuration", FAKE_AI_SETUP.jsonConfiguration],
])("%s puts its value on the clipboard", async (name, value) => {
  const { user } = await open(ON);

  await user.click(await screen.findByRole("button", { name }));

  expect(await navigator.clipboard.readText()).toBe(value);
  expect(await screen.findByText("Copied")).toBeInTheDocument();
});

it("shows the setup prompt first, and the two values as text", async () => {
  await open(ON);

  const buttons = await screen.findAllByRole("button");

  expect(buttons[0]).toHaveAccessibleName("Copy setup prompt");
  const section = screen.getByRole("region", { name: "AI apps" });
  expect(within(section).getByText(FAKE_AI_SETUP.program)).toBeInTheDocument();
  expect(within(section).getByText(FAKE_AI_SETUP.argument)).toBeInTheDocument();
});

it("works for any AI app, so it names none", async () => {
  await open(ON);

  const buttons = await screen.findAllByRole("button");

  expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Copy setup prompt",
    "Copy program",
    "Copy argument",
    "Copy JSON configuration",
  ]);
  expect(screen.getByRole("region", { name: "AI apps" })).not.toHaveTextContent(/Claude|Cursor|Copilot|ChatGPT/);
});

it("says when a value can't be copied", async () => {
  const { user } = await open(ON);
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("denied"));

  await user.click(await screen.findByRole("button", { name: "Copy program" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("Earshot Notes couldn't copy this. Try again.");
});

it("asks you to move the app when it runs from a temporary folder", async () => {
  await open({ state: "onFromTemporaryFolder" });

  expect(await screen.findByText(/Move Earshot Notes to your Applications folder/)).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});
