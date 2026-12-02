export const NEAR_BOTTOM_PX = 32;

export function isNearBottom(pane: { scrollHeight: number; scrollTop: number; clientHeight: number }): boolean {
  return pane.scrollHeight - pane.scrollTop - pane.clientHeight <= NEAR_BOTTOM_PX;
}
