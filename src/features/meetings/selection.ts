export type SelectMode = "single" | "toggle" | "range";

type ModifierKeys = Record<"shiftKey" | "metaKey" | "ctrlKey", boolean>;

export function selectMode({ shiftKey, metaKey, ctrlKey }: ModifierKeys): SelectMode {
  if (shiftKey) return "range";
  return metaKey || ctrlKey ? "toggle" : "single";
}

export interface Selection {
  ids: number[];
  anchor: number | null;
}

export function select(order: number[], current: Selection, clicked: number, mode: SelectMode): Selection {
  switch (mode) {
    case "single":
      return { ids: [clicked], anchor: clicked };
    case "toggle":
      return {
        ids: current.ids.includes(clicked) ? current.ids.filter((id) => id !== clicked) : [...current.ids, clicked],
        anchor: clicked,
      };
    case "range": {
      const from = order.indexOf(current.anchor ?? clicked);
      const to = order.indexOf(clicked);
      if (from === -1 || to === -1) return { ids: [clicked], anchor: clicked };
      const [start, end] = from <= to ? [from, to] : [to, from];
      return { ids: order.slice(start, end + 1), anchor: current.anchor ?? clicked };
    }
  }
}
