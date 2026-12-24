import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { savedSummary, seedMeeting, segment } from "../../testing/fakeBackend";
import { fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

async function searchFor(query: string) {
  const user = userEvent.setup();
  render(<App />);
  await user.type(within(sidebar()).getByRole("searchbox", { name: "Search meetings" }), query);
  return user;
}

const matchButton = (name: string | RegExp) => within(sidebar()).findByRole("button", { name });

describe("search matches", () => {
  it("shows where a meeting matched, with the words marked", async () => {
    fakeBackend([seedMeeting(1, "Standup")], [segment(1, 1, "them", 0, "The budget is final.")]);
    await searchFor("budg");

    const match = await matchButton("Transcript: The budget is final.");

    expect(within(match).getByText("budget").tagName).toBe("MARK");
    expect(within(match).getByText(/is final/).tagName).not.toBe("MARK");
  });

  it("names notes and summary matches by their tab", async () => {
    const backend = fakeBackend([seedMeeting(1, "Planning", "- move the budget"), seedMeeting(2, "Review")]);
    backend.state.summaries.set(2, savedSummary(2, "## Decisions\n- The budget doubles"));
    await searchFor("budget");

    expect(await matchButton("My notes: move the budget")).toBeInTheDocument();
    expect(await matchButton("Summary: The budget doubles")).toBeInTheDocument();
  });

  it("shows markup in a transcript as text", async () => {
    fakeBackend([seedMeeting(1, "Standup")], [segment(1, 1, "them", 0, 'Type <img src="x"> <b>budget</b> here.')]);
    await searchFor("budget");

    const match = await matchButton('Transcript: Type <img src="x"> <b>budget</b> here.');

    expect(match.querySelector("img, b")).toBeNull();
  });

  it("shows only the title when nothing else matches", async () => {
    fakeBackend([seedMeeting(1, "Budget review", "- agenda"), seedMeeting(2, "Planning", "- budget")]);
    await searchFor("budget review");
    await waitFor(() => expect(within(sidebar()).queryByRole("button", { name: /^Planning/ })).not.toBeInTheDocument());
    expect(within(sidebar()).getByRole("button", { name: /^Budget review/ })).toBeInTheDocument();

    expect(within(sidebar()).queryByRole("button", { name: /^(My notes|Summary|Transcript):/ })).not.toBeInTheDocument();
  });

  it("removes the matches when you clear the search", async () => {
    fakeBackend([seedMeeting(1, "Planning", "- move the budget")]);
    const user = await searchFor("budget");
    await matchButton("My notes: move the budget");

    await user.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("button", { name: /^My notes:/ })).not.toBeInTheDocument());
    expect(within(sidebar()).getByRole("button", { name: /^Planning/ })).toBeInTheDocument();
  });

  it("shows the matches of the next page", async () => {
    fakeBackend(Array.from({ length: 55 }, (_, i) => seedMeeting(i + 1, `Sync ${i + 1}`, `- budget ${i + 1}`)));
    const user = await searchFor("budget");
    await matchButton("My notes: budget 1");
    expect(within(sidebar()).queryByRole("button", { name: "My notes: budget 55" })).not.toBeInTheDocument();

    await user.click(await matchButton("Show more meetings"));

    expect(await matchButton("My notes: budget 55")).toBeInTheDocument();
    expect(await matchButton("My notes: budget 1")).toBeInTheDocument();
  });
});
