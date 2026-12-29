import { describe, expect, it } from "vitest";
import legacyFixture from "../../schema/fixtures/visual-packet-v1.json";
import fixture from "../../schema/generated/visual-packet.fixture.json";
import { type FrameLayout, readFrame } from "./packet";

function bytes() {
  return Uint8Array.from(fixture.bytes).buffer;
}
function changed(change: (view: DataView) => void) {
  const buffer = bytes();
  change(new DataView(buffer));
  return buffer;
}
describe("C-09 packet boundary", () => {
  it("accepts only explicit v1/v2 and checks a declared host version", () => {
    expect(readFrame(Uint8Array.from(legacyFixture.bytes).buffer).version).toBe(1);
    for (const version of [1, 2] as const) {
      const packet = changed((v) => v.setUint16(4, version, true));
      expect(readFrame(packet, undefined, version).version).toBe(version);
      expect(() => readFrame(packet, undefined, version === 1 ? 2 : 1)).toThrow();
    }
    for (const version of [0, 3, 65535])
      expect(() => readFrame(changed((v) => v.setUint16(4, version, true)))).toThrow();
  });
  it("reads Rust bytes as views with exact mark offsets and sparse timing", () => {
    const buffer = bytes();
    const frame = readFrame(buffer, fixture.layout as FrameLayout);
    expect(frame.time).toBe(1e9);
    expect(frame.firstTick).toBe(10);
    expect(frame.tick).toBe(12);
    expect(frame.pulses.bytes.buffer).toBe(buffer);
    expect(frame.pulses.count).toBe(2);
    expect(frame.pulses.bytes.getUint8(2)).toBe(3); // event replica, class zero first
    expect(frame.pulses.bytes.getFloat32(4, true)).toBe(0.5);
    expect(frame.pulses.bytes.getUint8(15)).toBe(2);
    expect(frame.pulses.bytes.getUint8(16 + 3)).toBe(1); // retry
    expect(frame.pulses.bytes.getUint8(16 + 12)).toBe(255);
    expect(frame.timing.bytes.getFloat64(8, true)).toBe(500);
    expect(frame.timing.bytes.getFloat64(24, true)).toBe(2);
    expect(frame.groups.bytes.getUint32(12, true)).toBe(1);
    expect(frame.densities.bytes.getFloat32(8, true)).toBe(5000);
  });
  it("rejects unknown, duplicate, overlapping, truncated and oversized sections", () => {
    for (const buffer of [
      new ArrayBuffer(16),
      new ArrayBuffer(1024 * 1024 + 1),
      bytes().slice(0, -1),
      changed((v) => v.setUint16(64, 99, true)),
      changed((v) => v.setUint16(80, 1, true)),
      changed((v) => v.setUint32(64 + 8, 64, true)),
      changed((v) => v.setUint32(68, 0xffffffff, true)),
      changed((v) => v.setUint16(60, 10, true)),
    ])
      expect(() => readFrame(buffer)).toThrow("Invalid simulator frame");
  });
  it("rejects invalid enum values, reserved bits, times and timing indices", () => {
    for (const mutate of [
      (v: DataView, p: number) => v.setUint8(p + 2, 5),
      (v: DataView, p: number) => v.setUint8(p + 15, 128),
      (v: DataView, p: number) => v.setFloat32(p + 8, Number.NaN, true),
      (v: DataView, p: number) => v.setUint16(p, 1, true),
      (v: DataView) => v.setUint32(v.getUint32(64 + 7 * 16 + 8, true), 2, true),
      (v: DataView) => v.setFloat64(40, Number.POSITIVE_INFINITY, true),
    ])
      expect(() =>
        readFrame(changed((v) => mutate(v, v.getUint32(64 + 6 * 16 + 8, true)))),
      ).toThrow();
  });
  it("rejects packets from another layout or run", () => {
    expect(() => readFrame(bytes(), { ...fixture.layout, epoch: 8 } as FrameLayout)).toThrow();
    expect(() => readFrame(bytes(), { ...fixture.layout, revision: 3 } as FrameLayout)).toThrow();
  });
});

it("bounds density counts before it reads any records", () => {
  const source = new Uint8Array(bytes());
  const old = new DataView(source.buffer);
  const directory = 64 + 8 * 16;
  const offset = old.getUint32(directory + 8, true);
  for (const count of [12_000, 16_385]) {
    const buffer = new ArrayBuffer(offset + count * 16);
    new Uint8Array(buffer).set(source.subarray(0, offset));
    const view = new DataView(buffer);
    view.setUint32(8, buffer.byteLength, true);
    view.setUint32(directory + 4, count, true);
    view.setUint32(directory + 12, count * 16, true);
    // Each zero record is a valid idle read on link/class zero.
    if (count === 12_000) expect(readFrame(buffer).densities.count).toBe(count);
    else expect(() => readFrame(buffer)).toThrow("Invalid simulator frame");
  }
});
