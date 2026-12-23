import { vi } from "vitest";

class FakeClipboardItem {
  readonly #data: Record<string, Promise<Blob>>;

  constructor(data: Record<string, Promise<Blob>>) {
    this.#data = data;
  }

  get types() {
    return Object.keys(this.#data);
  }

  async getType(type: string): Promise<Blob> {
    const blob = await this.#data[type];
    if (!blob) throw new Error(`no ${type} on this clipboard item`);
    if (blob.type !== type) throw new Error(`expected ${type}, got ${blob.type}`);
    return blob;
  }
}

export function fakeClipboard() {
  const held = new Map<string, string>();
  vi.stubGlobal("ClipboardItem", FakeClipboardItem);
  const write = vi.spyOn(navigator.clipboard, "write").mockImplementation(async (items) => {
    const contents = await Promise.all(
      items.flatMap((item) => item.types.map(async (type) => [type, await (await item.getType(type)).text()] as const)),
    );
    held.clear();
    for (const [type, text] of contents) held.set(type, text);
  });
  return { held, write };
}
