import { act, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { vi } from "vitest";
import type { MeetingDetail, TranscriptSegment } from "../lib/api";
import { createFakeBackend } from "./fakeBackend";

type Listener = (event: { payload: unknown }) => void;
const listeners = new Map<string, Set<Listener>>();

export function resetTauriMocks() {
  vi.mocked(invoke).mockReset();
  listeners.clear();
  vi.mocked(listen).mockImplementation(async (event, handler) => {
    const set = listeners.get(event) ?? new Set<Listener>();
    set.add(handler as Listener);
    listeners.set(event, set);
    return () => {
      set.delete(handler as Listener);
    };
  });
}

export function emit(event: string, payload: unknown) {
  act(() => listeners.get(event)?.forEach((listener) => listener({ payload })));
}

export function listenerCount(event: string) {
  return listeners.get(event)?.size ?? 0;
}

export function fakeBackend(seed: MeetingDetail[] = [], segments: TranscriptSegment[] = []) {
  const backend = createFakeBackend(seed, segments);
  vi.mocked(invoke).mockImplementation(backend.handle);
  return backend;
}

export function sidebar() {
  return screen.getByRole("navigation", { name: "Meetings" });
}
