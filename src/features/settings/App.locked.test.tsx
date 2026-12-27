import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import App from "../../App";
import { seedMeeting } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

it("shows restored meetings in the list without a restart", async () => {
  const backend = fakeBackend([seedMeeting(1, "Newer")]);
  backend.state.locked = [
    { name: "earshot-locked-2026-12-26", date: "2026-12-26", sizeBytes: 1, needsRecoveryKey: false },
  ];
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("button", { name: /Newer/ });
  await user.click(screen.getByRole("button", { name: "Settings" }));
  const restore = await screen.findByRole("button", { name: "Restore" });
  backend.state.meetingsToRestore = [seedMeeting(2, "Older meeting")];

  await user.click(restore);

  expect(await screen.findByRole("button", { name: /Older meeting/ })).toBeInTheDocument();
});
