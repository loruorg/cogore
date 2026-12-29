import { describe, expect, it } from "vitest";
import fixture from "../../schema/generated/visual-packet.fixture.json";
import { FrameBufferPool } from "./buffer-pool";
import { dispatchFrame } from "./client";
import { type FrameLayout, readFrame } from "./packet";

function send(pool: FrameBufferPool, epoch: number, sequence: number): ArrayBuffer {
  const buffer = pool.take();
  if (!buffer) throw new Error("No free buffer");
  const header = new DataView(buffer);
  header.setUint32(12, epoch, true);
  header.setUint32(16, sequence, true);
  pool.sent(buffer);
  return structuredClone(buffer, { transfer: [buffer] });
}
describe("three display buffers", () => {
  it("keeps only three lifetime buffers through resets and old reader returns", () => {
    const pool = new FrameBufferPool();
    pool.reset(7);
    const a = send(pool, 7, 1),
      b = send(pool, 7, 2),
      c = send(pool, 7, 3);
    new Uint8Array(a)[100] = 91;
    for (let epoch = 8; epoch <= 100; epoch++) {
      pool.reset(epoch);
      expect(pool.take()).toBeUndefined();
      expect(pool.available).toBe(0);
    }
    expect(new Uint8Array(a)[100]).toBe(91);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: c })).toBe(true);
    const current = send(pool, 100, 1);
    expect(pool.take()).toBeUndefined();
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: b })).toBe(true);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: b })).toBe(false);
    expect(pool.receive({ type: "returnFrame", epoch: 100, buffer: a })).toBe(false);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: a })).toBe(true);
    expect(pool.receive({ type: "returnFrame", epoch: 100, buffer: current })).toBe(true);
    expect(pool.available).toBe(3);
    pool.reset(101);
    const resumed = [send(pool, 101, 1), send(pool, 101, 2), send(pool, 101, 3)];
    expect(pool.take()).toBeUndefined();
    for (const buffer of resumed)
      expect(pool.receive({ type: "returnFrame", epoch: 101, buffer })).toBe(true);
    expect(pool.available).toBe(3);
  });

  it("keeps a buffer while an async callback still reads it", async () => {
    const buffer = Uint8Array.from(fixture.bytes).buffer;
    let release: () => void = () => {};
    const waiting = new Promise<void>((resolve) => {
      release = resolve;
    });
    const result = dispatchFrame(
      readFrame(buffer),
      fixture.layout as FrameLayout,
      [
        async (view) => {
          await waiting;
          expect(view.pulses.bytes.getUint8(2)).toBe(3);
        },
      ],
      () => structuredClone(buffer, { transfer: [buffer] }),
    );
    expect(buffer.byteLength).toBeGreaterThan(0);
    release();
    await result;
    expect(buffer.byteLength).toBe(0);
  });

  it("does not allocate a fourth buffer and rejects mismatched and duplicate returns", () => {
    const pool = new FrameBufferPool();
    pool.reset(7);
    const a = send(pool, 7, 1),
      b = send(pool, 7, 2),
      c = send(pool, 7, 3);
    expect(pool.take()).toBeUndefined();
    expect(pool.available).toBe(0);
    expect(pool.receive({ type: "returnFrame", epoch: 6, buffer: a })).toBe(false);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: a })).toBe(true);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: a })).toBe(false);
    pool.reset(8);
    expect(pool.available).toBe(1);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: b })).toBe(true);
    expect(pool.receive({ type: "returnFrame", epoch: 8, buffer: c })).toBe(false);
    expect(pool.receive({ type: "returnFrame", epoch: 7, buffer: c })).toBe(true);
    expect(pool.available).toBe(3);
  });
  it("keeps every view attached until the last reader finishes", () => {
    const buffer = Uint8Array.from(fixture.bytes).buffer,
      view = readFrame(buffer);
    const seen: number[] = [];
    dispatchFrame(
      view,
      fixture.layout as FrameLayout,
      [
        (v) => {
          seen.push(v.pulses.bytes.getUint8(2));
          expect(buffer.byteLength).toBeGreaterThan(0);
        },
        (v) => {
          seen.push(v.pulses.bytes.getUint8(18));
          expect(buffer.byteLength).toBeGreaterThan(0);
        },
      ],
      () => structuredClone(buffer, { transfer: [buffer] }),
    );
    expect(seen).toEqual([3, 1]);
    expect(buffer.byteLength).toBe(0);
  });
  it("returns a borrowed buffer after a reader throws", () => {
    const buffer = Uint8Array.from(fixture.bytes).buffer;
    expect(() =>
      dispatchFrame(
        readFrame(buffer),
        fixture.layout as FrameLayout,
        [
          () => {
            throw new Error("renderer");
          },
        ],
        () => structuredClone(buffer, { transfer: [buffer] }),
      ),
    ).toThrow("renderer");
    expect(buffer.byteLength).toBe(0);
  });
});
