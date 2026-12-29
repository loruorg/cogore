import { describe, expect, it } from "vitest";
import { KeyframeBuffer, KeyframeBufferError, type KeyframeLoan } from "./keyframe-buffers";

function gate() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

describe("exclusive keyframe buffers", () => {
  for (const kind of ["read", "write", "display"] satisfies KeyframeLoan[]) {
    it(`keeps a pending ${kind} attached and rejects release or reuse`, async () => {
      const owner = KeyframeBuffer.allocate(32),
        done = gate();
      let held: Uint8Array | undefined;
      const pending = owner.use(kind, async (bytes) => {
        held = bytes;
        bytes[0] = 17;
        await done.promise;
        expect(bytes.byteLength).toBe(32);
        expect(bytes[0]).toBe(17);
      });
      expect(owner.pendingBytes).toBe(32);
      expect(() => owner.release()).toThrowError(KeyframeBufferError);
      expect(() => owner.reuse(64)).toThrowError(KeyframeBufferError);
      await expect(owner.use("read", () => undefined)).rejects.toMatchObject({ code: "busy" });
      const transfer = owner.transferAvailable;
      done.resolve();
      await pending;
      expect(owner.pendingBytes).toBe(0);
      expect(owner.release()).toEqual({
        alreadyReleased: false,
        detached: transfer,
        releasedBytes: 32,
      });
      expect(held?.byteLength).toBe(transfer ? 0 : 32);
      expect(owner.release()).toEqual({ alreadyReleased: true, detached: false, releasedBytes: 0 });
    });
  }

  it("settles rejected writes before finally can release", async () => {
    const owner = KeyframeBuffer.allocate(8),
      done = gate();
    let held: Uint8Array | undefined;
    const write = owner.use("write", async (bytes) => {
      held = bytes;
      await done.promise;
      throw new Error("put rejected");
    });
    const failure = expect(write).rejects.toThrow("put rejected");
    expect(() => owner.release()).toThrowError(KeyframeBufferError);
    const transfer = owner.transferAvailable;
    done.resolve();
    try {
      await write;
    } catch {
      /* The same rejection is asserted below. */
    } finally {
      owner.release();
    }
    await failure;
    expect(held?.byteLength).toBe(transfer ? 0 : 8);
    expect(owner.pendingBytes).toBe(0);
    await expect(owner.use("read", () => 1)).rejects.toMatchObject({ code: "closed" });
  });

  it("uses a settled read without a copy and preserves a separate display packet", async () => {
    const read = new Uint8Array([1, 2, 3, 4]);
    const backing = read.buffer;
    const owner = KeyframeBuffer.adopt(read);
    expect(() => KeyframeBuffer.adopt(read)).toThrowError(KeyframeBufferError);
    const packet = new Uint8Array([7, 8]);
    await owner.use("read", (bytes) => {
      expect(bytes.buffer).toBe(backing);
      expect(Array.from(bytes)).toEqual([1, 2, 3, 4]);
    });
    owner.release();
    expect(Array.from(packet)).toEqual([7, 8]);
    expect(packet.byteLength).toBe(2);
  });

  it("reuses only idle storage and preserves bytes on growth and shrink", async () => {
    for (const transfer of ["auto", "never"] as const) {
      const owner = KeyframeBuffer.adopt(new Uint8Array([1, 2, 3, 4]), { transfer });
      const capable = owner.transferAvailable;
      let old: Uint8Array | undefined;
      await owner.use("read", (bytes) => {
        old = bytes;
      });
      owner.reuse(8);
      expect(old?.byteLength).toBe(capable ? 0 : 4);
      await owner.use("read", (bytes) => {
        expect(Array.from(bytes)).toEqual([1, 2, 3, 4, 0, 0, 0, 0]);
      });
      owner.reuse(2);
      await owner.use("read", (bytes) => {
        expect(Array.from(bytes)).toEqual([1, 2]);
      });
      const release = owner.release();
      expect(release.detached).toBe(capable);
      expect(owner.byteLength).toBe(0);
    }
  });

  it("does not detach in the safe fallback or lose bytes after a thrown callback", async () => {
    const bytes = new Uint8Array([5, 6]);
    const owner = KeyframeBuffer.adopt(bytes, { transfer: "never" });
    await expect(
      owner.use("read", () => {
        throw new Error("restore failed");
      }),
    ).rejects.toThrow("restore failed");
    expect(owner.pendingBytes).toBe(0);
    expect(Array.from(bytes)).toEqual([5, 6]);
    expect(owner.release().detached).toBe(false);
    expect(bytes.byteLength).toBe(2);
    expect(owner.released).toBe(true);
  });

  it("rejects empty, subview, shared, resizable and detached inputs", () => {
    for (const size of [0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY])
      expect(() => KeyframeBuffer.allocate(size)).toThrowError(KeyframeBufferError);
    for (const bytes of [
      new Uint8Array(),
      new Uint8Array(new ArrayBuffer(4), 1, 2),
      new Uint8Array(new SharedArrayBuffer(4)),
    ])
      expect(() => KeyframeBuffer.adopt(bytes)).toThrowError(KeyframeBufferError);
    const Resizable = ArrayBuffer as unknown as new (
      length: number,
      options: { maxByteLength: number },
    ) => ArrayBuffer;
    const resizable = new Resizable(4, { maxByteLength: 8 });
    if ((resizable as ArrayBuffer & { resizable?: boolean }).resizable)
      expect(() => KeyframeBuffer.adopt(new Uint8Array(resizable))).toThrowError(
        KeyframeBufferError,
      );
    const buffer = new ArrayBuffer(4),
      detached = new Uint8Array(buffer);
    structuredClone(buffer, { transfer: [buffer] });
    expect(() => KeyframeBuffer.adopt(detached)).toThrowError(KeyframeBufferError);
  });
});
