import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MarkMoment } from "./MarkMoment";
import { OUTCOME_MS } from "./useMarkMoment";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

async function markAndWait() {
  render(<MarkMoment />);
  fireEvent.click(screen.getByRole("button", { name: "Mark important moment" }));
  await act(async () => {});
}

describe("MarkMoment", () => {
  it("hides the confirmation after a moment", async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    await markAndWait();
    expect(screen.getByRole("status")).toHaveTextContent("Moment marked.");

    act(() => vi.advanceTimersByTime(OUTCOME_MS));

    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("keeps the reason for a failure on the screen", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValue({ kind: "conflict", message: "nothing is recording" });
    await markAndWait();

    act(() => vi.advanceTimersByTime(OUTCOME_MS));

    expect(screen.getByRole("alert")).toHaveTextContent("Nothing is recording.");
  });
});
