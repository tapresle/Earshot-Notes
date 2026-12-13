import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AppErrorBoundary } from "./AppErrorBoundary";

function Broken(): never {
  throw new Error("render failed");
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("AppErrorBoundary", () => {
  it("shows its children while they draw", () => {
    render(
      <AppErrorBoundary>
        <p>Meetings</p>
      </AppErrorBoundary>,
    );

    expect(screen.getByText("Meetings")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("replaces a window that fails to draw with a message and a Reload button", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    const reload = vi.fn();

    render(
      <AppErrorBoundary onReload={reload}>
        <Broken />
      </AppErrorBoundary>,
    );

    expect(screen.getByRole("alert")).toHaveTextContent("Earshot Notes ran into a problem");
    const button = screen.getByRole("button", { name: "Reload" });
    expect(button).toHaveFocus();
    expect(logged).toHaveBeenCalledWith(
      "the window stopped on an error while drawing",
      expect.objectContaining({ message: "render failed" }),
      expect.any(String),
    );

    await userEvent.click(button);
    expect(reload).toHaveBeenCalledOnce();
  });
});
