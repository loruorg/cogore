import { unzipSync, zipSync } from "fflate";
import { Decompress } from "fzstd";
import { fileLimit, imageLimit, imageTotal, limit, MiB, type Picture, valid } from "./cards.ts";

export const utf8 = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });
export function join(chunks: Uint8Array[]) {
  const bytes = new Uint8Array(chunks.reduce((total, chunk) => total + chunk.length, 0));
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.length;
  }
  return bytes;
}
function integer(value: number) {
  const bytes = [];
  while (value >= 128) {
    bytes.push(128 + (value % 128));
    value = Math.floor(value / 128);
  }
  return Uint8Array.from([...bytes, value]);
}
export function field(key: number, value: number | string | Uint8Array) {
  if (typeof value === "number") return join([integer(key * 8), integer(value)]);
  const data = typeof value === "string" ? utf8.encode(value) : value;
  return join([integer(key * 8 + 2), integer(data.length), data]);
}
function* strings(data: Uint8Array, key: number) {
  let at = 0;
  function read() {
    let n = 0;
    for (let i = 0; i < 8; i++) {
      const part = data[at++];
      valid(part !== undefined);
      n += (part & 127) * 128 ** i;
      if (part < 128) return n;
    }
    throw new RangeError();
  }
  while (at < data.length) {
    const tag = read();
    if (tag % 8 === 0) {
      read();
      continue;
    }
    valid(tag % 8 === 2);
    const length = read();
    valid(length <= data.length - at);
    if (tag === key * 8 + 2) yield data.subarray(at, at + length);
    at += length;
  }
}

/** A single Zstandard frame with raw blocks. Anki stores each file in its own frame. */
function pack(bytes: Uint8Array) {
  const header = Uint8Array.of(0x28, 0xb5, 0x2f, 0xfd, 0xa0, 0, 0, 0, 0);
  new DataView(header.buffer).setUint32(5, bytes.length, true);
  const chunks: Uint8Array[] = [header];
  let at = 0;
  do {
    const part = bytes.subarray(at, at + 131072);
    at += part.length;
    const size = (part.length << 3) + Number(at === bytes.length);
    chunks.push(Uint8Array.of(size, size >> 8, size >> 16), part);
  } while (at < bytes.length);
  return join(chunks);
}

/** Check the window and every block before the decoder allocates its history buffer. */
function unpack(bytes: Uint8Array, maximum: number) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  valid(view.getUint32(0, true) === 0xfd2fb528);
  const flags = view.getUint8(4);
  valid(!(flags & 11));
  const single = !!(flags & 32);
  const sizeCode = flags >> 6;
  let at = single ? 5 : 6;
  const length = sizeCode ? 2 ** sizeCode : Number(single);
  let expected = 0;
  for (let i = 0; i < length; i++) expected += view.getUint8(at++) * 256 ** i;
  if (sizeCode === 1) expected += 256;
  const window = view.getUint8(5);
  limit(
    expected > maximum ||
      (!single && 2 ** (10 + (window >> 3)) * (1 + (window & 7) / 8) > 64 * MiB),
  );
  for (let i = 0; ; i++) {
    limit(i > 65536);
    const block = view.getUint8(at) + view.getUint16(at + 1, true) * 256;
    const type = (block >> 1) & 3;
    valid(type !== 3 && block >> 3 <= 131072);
    at += 3 + (type === 1 ? 1 : block >> 3);
    if (block & 1) break;
  }
  valid(at + (flags & 4) === bytes.length);
  let size = 0;
  const chunks: Uint8Array[] = [];
  const stream = new Decompress((chunk) => {
    size += chunk.length;
    limit(size > maximum);
    chunks.push(chunk.slice());
  });
  stream.push(bytes, true);
  valid(!length || size === expected);
  return join(chunks);
}
export function openArchive(input: Uint8Array) {
  limit(input.length > fileLimit);
  let sum = 0,
    count = 0;
  const files = unzipSync(input, {
    filter(entry) {
      limit(++count > 20000);
      if (!/^(?:collection\.anki(?:2|21|21b)|media|\d+)$/u.test(entry.name)) return false;
      valid(
        entry.size <= input.length &&
          (entry.compression !== 0 || entry.size === entry.originalSize),
      );
      sum += entry.originalSize;
      limit(sum > 64 * MiB);
      return true;
    },
  });
  const modern = files["collection.anki21b"];
  const database = modern
    ? unpack(modern, 64 * MiB)
    : (files["collection.anki21"] ?? files["collection.anki2"]);
  valid(database && decoder.decode(database.subarray(0, 16)) === "SQLite format 3\u0000");
  const entries = new Map<string, string>();
  if (files.media) {
    limit(files.media.length > 4 * MiB);
    if (modern) {
      for (const entry of strings(unpack(files.media, 4 * MiB), 1)) {
        limit(entries.size >= 20000);
        const name = strings(entry, 1).next().value;
        valid(name && !entries.has(decoder.decode(name)));
        entries.set(decoder.decode(name), String(entries.size));
      }
    } else {
      const map: unknown = JSON.parse(decoder.decode(files.media));
      valid(typeof map === "object" && map !== null);
      for (const [id, name] of Object.entries(map))
        if (typeof name === "string" && /^\d+$/u.test(id)) entries.set(name, id);
    }
  }
  const used = new Set<string>();
  let total = 0;
  const cache = new Map<string, Omit<Picture, "side"> | undefined>();
  function image(name: string) {
    const id = entries.get(name);
    if (!id) return;
    if (!cache.has(id)) {
      cache.set(id, undefined);
      if (total >= (imageTotal * 4) / 3) return;
      const file = files[id];
      if (!file || file.length > imageLimit + 1024) return;
      try {
        const data = modern ? unpack(file, imageLimit) : file;
        const type = imageType(data);
        if (!type || data.length > imageLimit) return;
        const parts: string[] = [];
        for (let i = 0; i < data.length; i += 8192)
          parts.push(String.fromCharCode(...data.subarray(i, i + 8192)));
        cache.set(id, { type, base64: btoa(parts.join("")) });
      } catch {
        return;
      }
    }
    const pic = cache.get(id);
    if (!pic || total + pic.base64.length > (imageTotal * 4) / 3) return;
    total += pic.base64.length;
    used.add(id);
    return pic;
  }
  return { database, image, omitted: () => entries.size - used.size };
}

export function imageType(bytes: Uint8Array): Picture["type"] | undefined {
  const start = String.fromCharCode(...bytes.subarray(0, 12));
  if (start.startsWith("\x89PNG\r\n\x1a\n")) return "png";
  if (start.startsWith("\xff\xd8\xff")) return "jpeg";
  if (/^GIF8[79]a/u.test(start)) return "gif";
  if (start.startsWith("RIFF") && start.endsWith("WEBP")) return "webp";
}

export async function makeArchive(database: Uint8Array, media: Map<string, Uint8Array>) {
  const files: Record<string, Uint8Array> = {
    meta: field(1, 3),
    "collection.anki21b": pack(database),
  };
  const entries = [];
  for (const [name, bytes] of media) {
    // The package format requires the SHA-1 of the original file.
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-1", bytes.slice()));
    files[entries.length] = pack(bytes);
    entries.push(field(1, join([field(1, name), field(2, bytes.length), field(3, hash)])));
  }
  files.media = pack(join(entries));
  return zipSync(files, { level: 0 });
}
