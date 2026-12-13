export interface AttentionShape {
  architecture: string;
  blockCount: number;
  headCount: number;
  headCountKv: number | number[];
  embeddingLength: number;
  keyLength?: number;
  valueLength?: number;
}

export class TruncatedHeader extends Error {
  readonly needed: number;

  constructor(needed: number) {
    super(`the GGUF header needs more than the first ${needed} bytes`);
    this.needed = needed;
  }
}

const SCALAR_BYTES: Record<number, number> = { 0: 1, 1: 1, 2: 2, 3: 2, 4: 4, 5: 4, 6: 4, 7: 1, 10: 8, 11: 8, 12: 8 };
const STRING = 8;
const ARRAY = 9;

export function readAttentionShape(bytes: Uint8Array): AttentionShape {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let offset = 0;
  const take = (length: number) => {
    if (offset + length > bytes.byteLength) throw new TruncatedHeader(bytes.byteLength);
    const start = offset;
    offset += length;
    return start;
  };
  const u32 = () => view.getUint32(take(4), true);
  const u64 = () => Number(view.getBigUint64(take(8), true));
  const text = () => {
    const length = u64();
    return new TextDecoder().decode(bytes.subarray(take(length), offset));
  };
  const scalar = (type: number): number => {
    const size = SCALAR_BYTES[type];
    if (size === undefined) throw new Error(`the GGUF header has an unknown value type ${type}`);
    const at = take(size);
    switch (type) {
      case 0: return view.getUint8(at);
      case 1: return view.getInt8(at);
      case 2: return view.getUint16(at, true);
      case 3: return view.getInt16(at, true);
      case 4: return view.getUint32(at, true);
      case 5: return view.getInt32(at, true);
      case 6: return view.getFloat32(at, true);
      case 7: return view.getUint8(at);
      case 10: return Number(view.getBigUint64(at, true));
      case 11: return Number(view.getBigInt64(at, true));
      default: return view.getFloat64(at, true);
    }
  };
  const value = (type: number): string | number | (string | number)[] => {
    if (type === STRING) return text();
    if (type !== ARRAY) return scalar(type);
    const itemType = u32();
    const count = u64();
    const items: (string | number)[] = [];
    for (let i = 0; i < count; i++) items.push(itemType === STRING ? text() : scalar(itemType));
    return items;
  };

  if (new TextDecoder().decode(bytes.subarray(take(4), offset)) !== "GGUF") throw new Error("the file isn't a GGUF file");
  const version = u32();
  if (version < 2) throw new Error(`GGUF version ${version} is too old to read`);
  u64();
  const keyCount = u64();
  const metadata = new Map<string, string | number | (string | number)[]>();
  for (let i = 0; i < keyCount; i++) {
    const key = text();
    if (key.startsWith("tokenizer.")) break;
    metadata.set(key, value(u32()));
  }

  const architecture = metadata.get("general.architecture");
  if (typeof architecture !== "string") throw new Error("the GGUF header has no general.architecture");
  const number = (key: string) => {
    const found = metadata.get(`${architecture}.${key}`);
    return typeof found === "number" ? found : undefined;
  };
  const required = (key: string) => {
    const found = number(key);
    if (found === undefined) throw new Error(`the GGUF header has no ${architecture}.${key}`);
    return found;
  };
  const kv = metadata.get(`${architecture}.attention.head_count_kv`);
  const headCountKv = Array.isArray(kv) ? kv.map(Number) : typeof kv === "number" ? kv : required("attention.head_count");
  return {
    architecture,
    blockCount: required("block_count"),
    headCount: required("attention.head_count"),
    headCountKv,
    embeddingLength: required("embedding_length"),
    keyLength: number("attention.key_length"),
    valueLength: number("attention.value_length"),
  };
}

const F16_BYTES = 2;

export function kvCacheBytes(shape: AttentionShape, context: number): number {
  const headLength = shape.embeddingLength / shape.headCount;
  const keyLength = shape.keyLength ?? headLength;
  const valueLength = shape.valueLength ?? headLength;
  let perToken = 0;
  for (let layer = 0; layer < shape.blockCount; layer++) {
    const heads = Array.isArray(shape.headCountKv) ? (shape.headCountKv[layer] ?? 0) : shape.headCountKv;
    perToken += heads * (keyLength + valueLength) * F16_BYTES;
  }
  return perToken * context;
}
