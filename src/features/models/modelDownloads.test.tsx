import { act, renderHook, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AvailableModel } from "../../lib/api";
import { nth } from "../../testing/nth";
import { ModelDownloadsProvider, useModelDownloads } from "./modelDownloads";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

function model(installed: boolean): AvailableModel {
  return {
    id: "summary-model",
    displayName: "Summary Model",
    description: "A synthetic model for tests.",
    fileName: "summary-model.gguf",
    sizeBytes: 1000,
    huggingFace: { repo: "example/summary-model", quantization: "Q4_K_M", revision: "main" },
    recommended: true,
    installed,
    partialBytes: 0,
    download: null,
  };
}

type Answer = { list: AvailableModel[] } | { error: unknown };

const unreadable = { kind: "unavailable", message: "the models folder can't be read" };

function pendingLists() {
  const calls: { answer: (answer: Answer) => Promise<void> }[] = [];
  vi.mocked(invoke).mockImplementation(
    (command) =>
      new Promise((resolve, reject) => {
        if (command === "download_model") return resolve(undefined);
        if (command !== "available_models") throw new Error(`unexpected command ${command}`);
        calls.push({
          answer: (answer) => act(async () => ("list" in answer ? resolve(answer.list) : reject(answer.error))),
        });
      }),
  );
  return calls;
}

function renderDownloads() {
  return renderHook(() => useModelDownloads(), { wrapper: ModelDownloadsProvider });
}

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  vi.mocked(listen).mockImplementation(async () => () => {});
});

describe("ModelDownloadsProvider", () => {
  it("shows the newest list when an older refresh answers last", async () => {
    const calls = pendingLists();
    const { result } = renderDownloads();
    act(() => result.current.refresh());
    act(() => result.current.refresh());
    await waitFor(() => expect(calls).toHaveLength(2));

    await nth(calls, 1).answer({ list: [model(true)] });
    await nth(calls, 0).answer({ list: [model(false)] });

    expect(result.current.models).toEqual([model(true)]);
  });

  it("ignores an error from an older refresh", async () => {
    const calls = pendingLists();
    const { result } = renderDownloads();
    act(() => result.current.refresh());
    act(() => result.current.refresh());
    await waitFor(() => expect(calls).toHaveLength(2));

    await nth(calls, 1).answer({ list: [model(true)] });
    await nth(calls, 0).answer({ error: unreadable });

    expect(result.current.loadError).toBeNull();
    expect(result.current.models).toEqual([model(true)]);
  });

  it("shows the error from the newest refresh", async () => {
    const calls = pendingLists();
    const { result } = renderDownloads();
    act(() => result.current.refresh());
    act(() => result.current.refresh());
    await waitFor(() => expect(calls).toHaveLength(2));

    await nth(calls, 0).answer({ list: [model(false)] });
    await nth(calls, 1).answer({ error: unreadable });

    expect(result.current.loadError).toBe("The models folder can't be read.");
  });
  it("keeps a started download when a refresh from before it answers later", async () => {
    const calls = pendingLists();
    const { result } = renderDownloads();
    act(() => result.current.refresh());
    await waitFor(() => expect(calls).toHaveLength(1));
    await nth(calls, 0).answer({ list: [model(false)] });

    act(() => result.current.refresh());
    await waitFor(() => expect(calls).toHaveLength(2));
    await act(() => result.current.download(model(false)));
    await nth(calls, 1).answer({ list: [model(false)] });

    expect(result.current.models?.[0]?.download).toEqual({ phase: "downloading", received: 0, total: 1000 });
  });
});
