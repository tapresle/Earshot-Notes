import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, it, vi } from "vitest";
import type { LockedMeetings } from "../../lib/api";
import { FAKE_RECOVERY_KEY } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks } from "../../testing/appSetup";
import { LockedMeetingsSection } from "./LockedMeetingsSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const LOCKED: LockedMeetings = {
  name: "earshot-locked-2026-12-26",
  date: "2026-12-26",
  sizeBytes: 48_000_000,
  needsRecoveryKey: true,
};

function open(locked: LockedMeetings[], recording = false) {
  const backend = fakeBackend();
  backend.state.locked = locked;
  const user = userEvent.setup();
  const onRestored = vi.fn();
  render(<LockedMeetingsSection recording={recording} onRestored={onRestored} />);
  return { backend, user, onRestored };
}

it("shows nothing when no meetings are locked", async () => {
  open([]);

  await waitFor(() => expect(invoke).toHaveBeenCalledWith("locked_meetings"));

  expect(screen.queryByRole("heading", { name: "Locked meetings" })).not.toBeInTheDocument();
});

it("restores locked meetings with the recovery key", async () => {
  const { backend, user, onRestored } = open([LOCKED]);

  await user.click(await screen.findByRole("button", { name: "Restore" }));
  const confirm = screen.getByRole("button", { name: "Restore meetings" });
  expect(confirm).toBeDisabled();
  await user.type(screen.getByLabelText("Recovery key"), FAKE_RECOVERY_KEY);
  await user.click(confirm);

  expect(await screen.findByRole("status")).toHaveTextContent("Restored 5 meetings.");
  expect(backend.state.restored).toEqual([{ name: LOCKED.name, recoveryKey: FAKE_RECOVERY_KEY }]);
  expect(onRestored).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("button", { name: "Restore" })).not.toBeInTheDocument();
});

it("says when the kept audio still has to move", async () => {
  const { backend, user, onRestored } = open([{ ...LOCKED, needsRecoveryKey: false }]);
  backend.state.lockedAudioMoves = false;

  await user.click(await screen.findByRole("button", { name: "Restore" }));

  expect(await screen.findByRole("status")).toHaveTextContent(
    "Restored 5 meetings. Their kept audio couldn't be moved yet. Earshot Notes tries again the next time that it opens.",
  );
  expect(onRestored).toHaveBeenCalledTimes(1);
});

it("asks for no recovery key when this Mac still has it", async () => {
  const { backend, user } = open([{ ...LOCKED, needsRecoveryKey: false }]);

  await user.click(await screen.findByRole("button", { name: "Restore" }));

  expect(await screen.findByRole("status")).toHaveTextContent("Restored 5 meetings.");
  expect(backend.state.restored).toEqual([{ name: LOCKED.name, recoveryKey: null }]);
});

it("keeps the locked meetings and what you typed after a wrong recovery key", async () => {
  const { user, onRestored } = open([LOCKED]);
  await user.click(await screen.findByRole("button", { name: "Restore" }));

  await user.type(screen.getByLabelText("Recovery key"), "WRONG");
  await user.click(screen.getByRole("button", { name: "Restore meetings" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("The recovery key has a typing mistake.");
  expect(screen.getByLabelText("Recovery key")).toHaveValue("WRONG");
  expect(onRestored).not.toHaveBeenCalled();
});

it("says that a delete includes the kept audio, and deletes only after you confirm", async () => {
  const { backend, user } = open([LOCKED]);

  await user.click(await screen.findByRole("button", { name: "Delete" }));
  const confirmation = screen.getByRole("group", { name: "Delete locked meetings" });
  expect(confirmation).toHaveTextContent("their kept audio recordings");
  expect(confirmation).toHaveTextContent("You can't undo this.");
  expect(backend.state.locked).toHaveLength(1);
  await user.click(screen.getByRole("button", { name: "Delete meetings and audio" }));

  await waitFor(() => expect(backend.state.locked).toHaveLength(0));
  expect(await screen.findByRole("status")).toHaveTextContent("Deleted the locked meetings.");
});

it("deletes nothing when you cancel", async () => {
  const { backend, user } = open([LOCKED]);
  await user.click(await screen.findByRole("button", { name: "Delete" }));

  await user.click(screen.getByRole("button", { name: "Cancel" }));

  expect(backend.state.locked).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Delete" })).toHaveFocus();
});

it("says when a delete fails", async () => {
  const { backend, user } = open([LOCKED]);
  backend.state.lockedError = { kind: "unavailable", message: "the locked meetings couldn't be moved or deleted" };
  await user.click(await screen.findByRole("button", { name: "Delete" }));

  await user.click(screen.getByRole("button", { name: "Delete meetings and audio" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("The locked meetings couldn't be moved or deleted.");
});

it("can't restore during a recording, and says why", async () => {
  open([LOCKED], true);

  const restore = await screen.findByRole("button", { name: "Restore" });

  expect(restore).toBeDisabled();
  expect(restore).toHaveAccessibleDescription("Stop recording to restore meetings.");
});
