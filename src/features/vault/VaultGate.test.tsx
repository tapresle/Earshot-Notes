import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import statuses from "../../../src-tauri/tests/fixtures/shared/vault-status.json";
import { Root } from "../../Root";
import type { VaultStatus } from "../../lib/api";
import { FAKE_RECOVERY_KEY, seedMeeting } from "../../testing/fakeBackend";
import { emit, fakeBackend, listenerCount, resetTauriMocks } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

function openWith(vault: VaultStatus) {
  const backend = fakeBackend([seedMeeting(1, "Sync")]);
  backend.state.vault = vault;
  const user = userEvent.setup();
  render(<Root />);
  return { backend, user };
}

const meetingsAreShown = () => screen.queryByRole("navigation", { name: "Meetings" }) !== null;

describe("before the meetings open", () => {
  it("shows the meetings when the database is open", async () => {
    openWith({ state: "ready" });

    expect(await screen.findByRole("button", { name: /Sync/ })).toBeInTheDocument();
  });

  it.each(statuses.filter(({ state }) => state !== "ready"))("keeps the meetings hidden while the status is %o", async (status) => {
    openWith(status as VaultStatus);

    await waitFor(() => expect(listenerCount("vault:changed")).toBe(1));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("vault_status"));

    expect(meetingsAreShown()).toBe(false);
    expect(invoke).not.toHaveBeenCalledWith("list_meetings", expect.anything());
  });

  it("says that it encrypts the meetings, and then shows them", async () => {
    openWith({ state: "opening" });
    await waitFor(() => expect(listenerCount("vault:changed")).toBe(1));

    emit("vault:changed", { state: "encrypting" });
    expect(await screen.findByRole("heading", { name: "Encrypting your meetings" })).toBeInTheDocument();
    emit("vault:changed", { state: "ready" });

    expect(await screen.findByRole("button", { name: /Sync/ })).toBeInTheDocument();
  });

  it("keeps a newer status when the first answer arrives late", async () => {
    const backend = fakeBackend([seedMeeting(1, "Sync")]);
    let answer = (_status: VaultStatus) => {};
    vi.mocked(invoke).mockImplementation((command, args) =>
      command === "vault_status"
        ? new Promise((resolve) => (answer = resolve as typeof answer))
        : backend.handle(command, args),
    );
    render(<Root />);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("vault_status"));

    emit("vault:changed", { state: "ready" });
    answer({ state: "opening" });

    expect(await screen.findByRole("button", { name: /Sync/ })).toBeInTheDocument();
  });

  it("offers only another try after an error that can pass", async () => {
    const { backend, user } = openWith({ state: "failed", message: "the keychain returned error -25308" });

    expect(await screen.findByRole("alert")).toHaveTextContent("The keychain returned error -25308.");
    expect(screen.getAllByRole("button")).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(backend.state.vaultOpened).toBe(1);
  });
});

describe("a locked database", () => {
  it.each([
    ["noKey", /has no key/],
    ["keyDoesNotOpen", /key on this Mac doesn't open/],
  ] as const)("explains why it is locked: %s", async (reason, explanation) => {
    openWith({ state: "locked", reason });

    expect(await screen.findByRole("heading", { name: "Enter your recovery key" })).toBeInTheDocument();
    expect(screen.getByText(explanation)).toBeInTheDocument();
  });

  it("opens with the recovery key", async () => {
    const { user } = openWith({ state: "locked", reason: "noKey" });
    const open = await screen.findByRole("button", { name: "Open my meetings" });
    expect(open).toBeDisabled();

    await user.type(screen.getByLabelText("Recovery key"), FAKE_RECOVERY_KEY);
    await user.click(open);

    expect(invoke).toHaveBeenCalledWith("unlock_vault", { recoveryKey: FAKE_RECOVERY_KEY });
    emit("vault:changed", { state: "ready" });
    expect(await screen.findByRole("button", { name: /Sync/ })).toBeInTheDocument();
  });

  it("says when the recovery key is wrong and keeps what you typed", async () => {
    const { user } = openWith({ state: "locked", reason: "noKey" });
    const field = await screen.findByLabelText("Recovery key");

    await user.type(field, "WRONG");
    await user.click(screen.getByRole("button", { name: "Open my meetings" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("This recovery key is for a different database.");
    expect(field).toHaveValue("WRONG");
    expect(field).toHaveAccessibleDescription("This recovery key is for a different database.");
  });

  it("explains what continuing without the meetings does, and asks first", async () => {
    const { backend, user } = openWith({ state: "locked", reason: "noKey" });

    await user.click(await screen.findByRole("button", { name: "Continue without my meetings" }));

    const dialog = screen.getByRole("dialog", { name: "Continue without your meetings?" });
    expect(dialog).toHaveTextContent("Nobody can open them without the recovery key.");
    expect(backend.state.vaultSetAside).toBe(0);
    await user.click(screen.getByRole("button", { name: "Continue without them" }));
    expect(backend.state.vaultSetAside).toBe(1);
  });

  it("changes nothing when you cancel", async () => {
    const { backend, user } = openWith({ state: "locked", reason: "noKey" });
    await user.click(await screen.findByRole("button", { name: "Continue without my meetings" }));

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.state.vaultSetAside).toBe(0);
  });

  it("says when the old meetings couldn't be moved", async () => {
    const { backend, user } = openWith({ state: "locked", reason: "noKey" });
    backend.state.vaultSetAsideError = { kind: "unavailable", message: "your old meetings couldn't be moved" };
    await user.click(await screen.findByRole("button", { name: "Continue without my meetings" }));

    await user.click(screen.getByRole("button", { name: "Continue without them" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Your old meetings couldn't be moved.");
  });
});

describe("the recovery key message", () => {
  function openWithNewKey() {
    const backend = fakeBackend([seedMeeting(1, "Sync")]);
    backend.state.recoveryKeySaved = false;
    const user = userEvent.setup();
    render(<Root />);
    return { backend, user };
  }

  it("shows the key and closes only with OK", async () => {
    const { backend, user } = openWithNewKey();

    expect(await screen.findByRole("heading", { name: "Save your recovery key" })).toBeInTheDocument();
    expect(screen.getByText(FAKE_RECOVERY_KEY)).toBeInTheDocument();
    expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual(["Copy", "OK"]);
    await user.keyboard("{Escape}");
    expect(meetingsAreShown()).toBe(false);
    await user.click(screen.getByRole("button", { name: "OK" }));

    expect(await screen.findByRole("button", { name: /Sync/ })).toBeInTheDocument();
    expect(backend.state.recoveryKeySaved).toBe(true);
  });

  it("stays when OK couldn't be saved", async () => {
    const { backend, user } = openWithNewKey();
    backend.state.confirmRecoveryKeyError = { kind: "unavailable", message: "the disk is full" };

    await user.click(await screen.findByRole("button", { name: "OK" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("The disk is full.");
    expect(meetingsAreShown()).toBe(false);
  });

  it("copies the key", async () => {
    const { user } = openWithNewKey();
    const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();

    await user.click(await screen.findByRole("button", { name: "Copy" }));

    expect(writeText).toHaveBeenCalledWith(FAKE_RECOVERY_KEY);
    expect(await screen.findByText("Copied")).toBeInTheDocument();
  });

  it("says when the key couldn't be copied", async () => {
    const { user } = openWithNewKey();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("denied"));

    await user.click(await screen.findByRole("button", { name: "Copy" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Earshot Notes couldn't copy the recovery key.");
  });

  it("never keeps you from your meetings when the key can't be read", async () => {
    const { backend } = openWithNewKey();
    backend.state.recoveryKeyError = { kind: "unavailable", message: "the keychain returned error -25308" };

    expect(await screen.findByRole("button", { name: /Sync/ })).toBeInTheDocument();
    expect(backend.state.recoveryKeySaved).toBe(false);
  });
});
