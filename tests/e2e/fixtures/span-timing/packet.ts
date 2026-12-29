import { encodeLatencyNs } from "../../../../packages/schema/src/display-latency";
import { FRAME_SECTION_STRIDES, readFrame } from "../../../../packages/sim/src/packet";

/** Explicit display input. This fixture does not claim a native physical run. */
export function timingPacket(epoch: number, streams: boolean, version: 1 | 2 = 2) {
  const perGroup = streams ? 30 : 4;
  const counts = [0, 2, 2, 0, 9, 2, perGroup * 2, 0, 2];
  let used = 208;
  const offsets = counts.map((count, index) => {
    used = (used + 7) & ~7;
    const start = used;
    used += count * (FRAME_SECTION_STRIDES[index] ?? 0);
    return start;
  });
  const buffer = new ArrayBuffer(used);
  const bytes = new DataView(buffer);
  bytes.setUint32(0, 0x31475643, true);
  bytes.setUint16(4, version, true);
  bytes.setUint16(6, 64, true);
  bytes.setUint32(8, used, true);
  bytes.setUint32(12, epoch, true);
  bytes.setUint32(20, 1, true);
  bytes.setFloat64(32, 1, true);
  bytes.setFloat64(40, 1, true);
  bytes.setUint16(60, 9, true);
  for (let i = 0; i < 9; i++) {
    const at = 64 + i * 16;
    const stride = FRAME_SECTION_STRIDES[i] ?? 0;
    const count = counts[i] ?? 0;
    bytes.setUint16(at, i + 1, true);
    bytes.setUint16(at + 2, stride, true);
    bytes.setUint32(at + 4, count, true);
    bytes.setUint32(at + 8, offsets[i] ?? 0, true);
    bytes.setUint32(at + 12, count * stride, true);
  }
  // First pulse and response: 1 ns L1. Second group: 80 ns DRAM.
  for (let link = 0; link < 2; link++) {
    const ns = link ? 80 : 1;
    const gauge = (offsets[1] ?? 0) + link * 8;
    bytes.setUint8(gauge, 128);
    bytes.setUint16(gauge + 2, version === 2 ? encodeLatencyNs(ns) : 1, true);
    const group = (offsets[5] ?? 0) + link * 12;
    bytes.setUint32(group, link, true);
    bytes.setUint32(group + 4, link * perGroup, true);
    bytes.setUint32(group + 8, perGroup, true);
    for (let i = 0; i < perGroup; i++) {
      const at = (offsets[6] ?? 0) + (link * perGroup + i) * 16;
      bytes.setUint16(at, link, true);
      bytes.setFloat32(at + 8, 1e9 / ns, true);
      bytes.setUint8(at + 13, 24);
      bytes.setUint8(at + 14, i === 1 ? 1 : 0);
    }
    const density = (offsets[8] ?? 0) + link * 16;
    bytes.setUint16(density, link, true);
    bytes.setUint32(density + 4, link, true);
    bytes.setFloat32(density + 8, 100, true);
    bytes.setUint8(density + 12, 128);
  }
  return readFrame(buffer);
}
