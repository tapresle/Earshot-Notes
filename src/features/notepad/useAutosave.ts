import { useCallback, useEffect, useRef, useState } from "react";

export type SaveStatus = "saved" | "unsaved" | "saving" | "error";

export function useAutosave(save: (value: string) => Promise<unknown>, delayMs = 500) {
  const [status, setStatus] = useState<SaveStatus>("saved");
  const saveRef = useRef(save);
  const pending = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const queue = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    saveRef.current = save;
  });

  const flush = useCallback(() => {
    clearTimeout(timer.current);
    queue.current = queue.current.then(async () => {
      const value = pending.current;
      if (value === null) return;
      pending.current = null;
      setStatus("saving");
      try {
        await saveRef.current(value);
        setStatus(pending.current === null ? "saved" : "unsaved");
      } catch {
        pending.current ??= value;
        setStatus("error");
      }
    });
    return queue.current;
  }, []);

  const schedule = useCallback(
    (value: string) => {
      pending.current = value;
      setStatus("unsaved");
      clearTimeout(timer.current);
      timer.current = setTimeout(flush, delayMs);
    },
    [flush, delayMs],
  );

  useEffect(() => () => void flush(), [flush]);

  return { status, schedule, flush };
}
