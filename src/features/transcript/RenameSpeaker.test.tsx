import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { seedMeeting, segment } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

const transcript = () => within(screen.getByRole("complementary", { name: "Transcript" }));

async function openMeeting() {
  const backend = fakeBackend(
    [seedMeeting(1, "Design sync"), seedMeeting(2, "Retro")],
    [
      segment(1, 1, "them", 0, "Thanks for joining.", "Speaker 1"),
      segment(2, 1, "me", 2_000, "Happy to.", null),
      segment(3, 1, "them", 4_000, "Let's start.", "Speaker 1"),
      segment(4, 1, "them", 6_000, "Sounds good.", "Ava Stone"),
      segment(5, 1, "them", 8_000, "One more thing.", null),
      segment(6, 2, "them", 0, "Other meeting.", "Speaker 1"),
    ],
  );
  const user = userEvent.setup();
  render(<App />);
  await user.click(await within(sidebar()).findByRole("button", { name: /^Design sync,/ }));
  await transcript().findByText("Thanks for joining.");
  return { backend, user };
}

const speakers = () =>
  transcript()
    .getAllByRole("listitem")
    .map((item) => item.querySelector(".speaker")?.firstChild?.textContent);

describe("Rename a speaker", () => {
  it("offers a rename only on named participant lines", async () => {
    await openMeeting();

    expect(transcript().getAllByRole("button", { name: "Rename Speaker 1" })).toHaveLength(2);
    expect(transcript().getByRole("button", { name: "Rename Ava Stone" })).toBeInTheDocument();
    expect(transcript().queryByRole("button", { name: /Rename Me/ })).not.toBeInTheDocument();
    expect(transcript().queryByRole("button", { name: /Rename Meeting Participants/ })).not.toBeInTheDocument();
  });

  it("renames every line of the speaker in this meeting only", async () => {
    const { backend, user } = await openMeeting();
    await user.click(transcript().getAllByRole("button", { name: "Rename Speaker 1" })[0]!);
    const dialog = screen.getByRole("dialog", { name: "Rename Speaker 1" });
    expect(within(dialog).getByText(/Changes 2 lines in this meeting/)).toBeInTheDocument();

    const field = within(dialog).getByRole("combobox", { name: "Name" });
    await user.clear(field);
    await user.type(field, "Cy Park{Enter}");

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(speakers()).toEqual(["Cy Park", "Me", "Cy Park", "Ava Stone", "Meeting Participants"]);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("rename_speaker", { meetingId: 1, from: "Speaker 1", to: "Cy Park" });
    expect(await backend.handle("list_transcript", { meetingId: 2 })).toEqual([
      expect.objectContaining({ speaker: "Speaker 1" }),
    ]);
  });

  it("says when a rename merges two speakers", async () => {
    const { user } = await openMeeting();
    await user.click(transcript().getAllByRole("button", { name: "Rename Speaker 1" })[0]!);
    const dialog = screen.getByRole("dialog", { name: "Rename Speaker 1" });
    const field = within(dialog).getByRole("combobox", { name: "Name" });

    await user.clear(field);
    await user.type(field, "Ava Stone");

    expect(within(dialog).getByText("Ava Stone is already in this meeting, so the two become one speaker.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Merge" }));

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(speakers()).toEqual(["Ava Stone", "Me", "Ava Stone", "Ava Stone", "Meeting Participants"]);
  });

  it("keeps the dialog open and says why when the name is empty", async () => {
    const { user } = await openMeeting();
    await user.click(transcript().getByRole("button", { name: "Rename Ava Stone" }));
    const dialog = screen.getByRole("dialog", { name: "Rename Ava Stone" });

    await user.clear(within(dialog).getByRole("combobox", { name: "Name" }));
    await user.click(within(dialog).getByRole("button", { name: "Rename" }));

    expect(within(dialog).getByRole("alert")).toHaveTextContent("Type a name.");
    expect(vi.mocked(invoke).mock.calls.map(([command]) => command)).not.toContain("rename_speaker");
  });

  it("changes nothing when you cancel", async () => {
    const { user } = await openMeeting();
    await user.click(transcript().getByRole("button", { name: "Rename Ava Stone" }));
    const dialog = screen.getByRole("dialog", { name: "Rename Ava Stone" });
    await user.type(within(dialog).getByRole("combobox", { name: "Name" }), " Jr");

    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(speakers()).toEqual(["Speaker 1", "Me", "Speaker 1", "Ava Stone", "Meeting Participants"]);
  });
});
