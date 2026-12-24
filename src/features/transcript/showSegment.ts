const HIGHLIGHT_MS = 2000;

export const segmentElementId = (segmentId: number) => `segment-${segmentId}`;

export function showSegment(segmentId: number, startMs: number, takeFocus = true): boolean {
  const target = document.getElementById(segmentElementId(segmentId)) ?? nearest(startMs);
  if (!target) return false;
  target.scrollIntoView?.({ block: "center" });
  if (takeFocus) target.focus({ preventScroll: true });
  target.classList.add("is-cited");
  window.setTimeout(() => target.classList.remove("is-cited"), HIGHLIGHT_MS);
  return true;
}

function nearest(startMs: number): HTMLElement | null {
  let best: HTMLElement | null = null;
  let bestDistance = Infinity;
  for (const element of document.querySelectorAll<HTMLElement>("[data-start-ms]")) {
    const distance = Math.abs(Number(element.dataset.startMs) - startMs);
    if (distance < bestDistance) {
      best = element;
      bestDistance = distance;
    }
  }
  return best;
}
