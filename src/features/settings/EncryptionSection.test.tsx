import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { FAKE_RECOVERY_KEY } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks } from "../../testing/appSetup";
import { EncryptionSection } from "./EncryptionSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

function open() {
  const backend = fakeBackend();
  const user = userEvent.setup();
  render(<EncryptionSection />);
  return { backend, user };
}

it("shows the recovery key after macOS confirms who you are, and hides it again", async () => {
  const { user } = open();
  expect(screen.queryByText(FAKE_RECOVERY_KEY)).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Show recovery key" }));
  expect(await screen.findByText(FAKE_RECOVERY_KEY)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Hide" }));

  expect(screen.queryByText(FAKE_RECOVERY_KEY)).not.toBeInTheDocument();
});

it("shows nothing when you cancel the macOS prompt", async () => {
  const { backend, user } = open();
  backend.state.ownerConfirms = false;

  await user.click(screen.getByRole("button", { name: "Show recovery key" }));

  expect(await screen.findByRole("button", { name: "Show recovery key" })).toBeEnabled();
  expect(screen.queryByText(FAKE_RECOVERY_KEY)).not.toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

it("says when the key can't be shown", async () => {
  const { backend, user } = open();
  backend.state.recoveryKeyError = { kind: "unavailable", message: "set a password for your Mac account" };

  await user.click(screen.getByRole("button", { name: "Show recovery key" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("Set a password for your Mac account.");
});
