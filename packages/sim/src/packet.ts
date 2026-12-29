/** C-09 display bytes. This module does not create one object per mark. */
import type { DisplayVersion } from "@cogore/schema";
export const FRAME_MAGIC = 0x31475643;
export const FRAME_VERSION = 2;
export const FRAME_HEADER_BYTES = 64;
export const FRAME_MAX_BYTES = 1024 * 1024;
export const FRAME_MAX_PULSES = 4096;
export const FRAME_MAX_DENSITIES = 16_384;
export const PULSE_BYTES = 16;
export const FRAME_SECTION_STRIDES = [8, 8, 40, 16, 8, 12, 16, 16, 16] as const;
export const PULSE_KIND_CODES = { read: 0, write: 1, stream: 2, event: 3, token: 4 } as const;
export const PULSE_OUTCOME_CODES = { ok: 0, retry: 1, error: 2, dropped: 3 } as const;
export const PULSE_DIRECTION_CODES = { request: 0, response: 1 } as const;
export const PULSE_FLAGS = { turn: 1, replica: 2, relaunch: 4 } as const;

export interface FrameSection {
  readonly count: number;
  readonly stride: number;
  readonly bytes: DataView;
}
export interface FrameView {
  readonly buffer: ArrayBuffer;
  readonly version: DisplayVersion;
  readonly epoch: number;
  readonly sequence: number;
  readonly layoutRevision: number;
  readonly firstTick: number;
  readonly tick: number;
  readonly timeOrigin: number;
  readonly time: number;
  readonly costUsdMonth: number;
  readonly complete: boolean;
  readonly overflow: boolean;
  readonly parts: FrameSection;
  readonly links: FrameSection;
  readonly classes: FrameSection;
  readonly targets: FrameSection;
  readonly correctness: FrameSection;
  readonly groups: FrameSection;
  readonly pulses: FrameSection;
  readonly timing: FrameSection;
  readonly densities: FrameSection;
}
export interface FrameLayout {
  type: "layout";
  epoch: number;
  revision: number;
  partIds: readonly string[];
  connectionIds: readonly string[];
  classIds: readonly string[];
  targets: readonly {
    metric: string;
    class: string | null;
    min: number | null;
    max: number | null;
  }[];
}
export interface BinaryFrameMessage {
  type: "frame";
  buffer: ArrayBuffer;
  /** Publish this gauge before the paused control state becomes visible. */
  paused?: boolean;
}
export interface ReturnFrameMessage {
  type: "returnFrame";
  epoch: number;
  buffer: ArrayBuffer;
}

function invalid(): never {
  throw new Error("Invalid simulator frame.");
}
function finite(value: number): void {
  if (!Number.isFinite(value)) invalid();
}
function nonnegative(value: number): void {
  finite(value);
  if (value < 0) invalid();
}
// A parser call is synchronous. Reuse this bounded scratch array between calls.
const timingKinds = new Uint8Array(FRAME_MAX_PULSES);

/** Validate once before passing views to the renderer. No untrusted count allocates memory. */
export function readFrame(
  buffer: ArrayBuffer,
  layout?: FrameLayout,
  expectedVersion?: DisplayVersion,
): FrameView {
  if (buffer.byteLength < 208 || buffer.byteLength > FRAME_MAX_BYTES) invalid();
  const view = new DataView(buffer);
  const used = view.getUint32(8, true);
  const version = view.getUint16(4, true);
  if (used < 208 || used > buffer.byteLength) invalid();
  if (
    view.getUint32(0, true) !== FRAME_MAGIC ||
    (version !== 1 && version !== 2) ||
    (expectedVersion !== undefined && version !== expectedVersion) ||
    view.getUint16(6, true) !== 64 ||
    view.getUint16(60, true) !== 9 ||
    view.getUint16(62, true) !== 0 ||
    view.getUint32(56, true) > 3
  )
    invalid();
  if (view.getUint32(24, true) > view.getUint32(28, true)) invalid();
  for (const at of [32, 40, 48]) finite(view.getFloat64(at, true));
  // Sections are canonical, ordered, aligned, and non-overlapping. This also
  // rejects unknown and duplicate kinds before any count-dependent work.
  let end = 208;
  for (let index = 0; index < 9; index++) {
    const at = 64 + index * 16;
    const stride = FRAME_SECTION_STRIDES[index];
    const count = view.getUint32(at + 4, true);
    const offset = view.getUint32(at + 8, true);
    const length = view.getUint32(at + 12, true);
    if (
      view.getUint16(at, true) !== index + 1 ||
      view.getUint16(at + 2, true) !== stride ||
      count * stride !== length ||
      offset !== ((end + 7) & ~7) ||
      offset + length > used
    )
      invalid();
    for (let pad = end; pad < offset; pad++) if (view.getUint8(pad)) invalid();
    end = offset + length;
  }
  if (end !== used) invalid();
  const count = (index: number) => view.getUint32(68 + index * 16, true);
  if (
    count(0) > 65535 ||
    count(1) > 65535 ||
    count(4) !== 9 ||
    count(5) !== count(2) ||
    count(6) > FRAME_MAX_PULSES ||
    count(7) > count(6) * 2 ||
    count(8) > FRAME_MAX_DENSITIES
  )
    invalid();
  if (
    layout &&
    (view.getUint32(12, true) !== layout.epoch ||
      view.getUint32(20, true) !== layout.revision ||
      count(0) !== layout.partIds.length ||
      count(1) !== layout.connectionIds.length ||
      count(2) !== layout.classIds.length ||
      count(3) !== layout.targets.length)
  )
    invalid();
  const section = (index: number): FrameSection => ({
    count: count(index),
    stride: FRAME_SECTION_STRIDES[index] ?? invalid(),
    bytes: new DataView(
      buffer,
      view.getUint32(72 + index * 16, true),
      view.getUint32(76 + index * 16, true),
    ),
  });
  const parts = section(0),
    links = section(1),
    classes = section(2),
    targets = section(3),
    correctness = section(4),
    groups = section(5),
    pulses = section(6),
    timing = section(7),
    densities = section(8);
  for (let at = 0; at < parts.bytes.byteLength; at += 8)
    if (parts.bytes.getUint8(at + 6) > 6 || parts.bytes.getUint8(at + 7)) invalid();
  for (let at = 0; at < links.bytes.byteLength; at += 8)
    if (links.bytes.getUint8(at + 1) > 1 || links.bytes.getUint16(at + 6, true)) invalid();
  for (let at = 0; at < classes.bytes.byteLength; at += 8)
    nonnegative(classes.bytes.getFloat64(at, true));
  for (let at = 0; at < correctness.bytes.byteLength; at += 8)
    nonnegative(correctness.bytes.getFloat64(at, true));
  for (let at = 0; at < targets.bytes.byteLength; at += 16) {
    finite(targets.bytes.getFloat64(at, true));
    if (
      targets.bytes.getUint8(at + 12) > 1 ||
      targets.bytes.getUint8(at + 13) ||
      targets.bytes.getUint16(at + 14, true)
    )
      invalid();
  }
  let first = 0;
  for (let group = 0; group < groups.count; group++) {
    const at = group * 12;
    if (
      groups.bytes.getUint32(at, true) !== group ||
      groups.bytes.getUint32(at + 4, true) !== first
    )
      invalid();
    first += groups.bytes.getUint32(at + 8, true);
    if (first > pulses.count) invalid();
  }
  if (first !== pulses.count) invalid();
  for (let at = 0; at < pulses.bytes.byteLength; at += 16) {
    if (
      pulses.bytes.getUint16(at, true) >= links.count ||
      pulses.bytes.getUint8(at + 2) > 4 ||
      pulses.bytes.getUint8(at + 3) > 3 ||
      pulses.bytes.getUint8(at + 14) > 1 ||
      pulses.bytes.getUint8(at + 15) & ~7
    )
      invalid();
    finite(pulses.bytes.getFloat32(at + 4, true));
    const speed = pulses.bytes.getFloat32(at + 8, true);
    finite(speed);
    if (speed <= 0) invalid();
  }
  timingKinds.fill(0, 0, pulses.count);
  for (let at = 0; at < timing.bytes.byteLength; at += 16) {
    const index = timing.bytes.getUint32(at, true),
      kind = timing.bytes.getUint32(at + 4, true);
    if (index >= pulses.count || kind > 1 || (timingKinds[index] ?? 0) & (1 << kind)) invalid();
    timingKinds[index] = (timingKinds[index] ?? 0) | (1 << kind);
    const value = timing.bytes.getFloat64(at + 8, true);
    finite(value);
    if (
      (kind === 0 && pulses.bytes.getUint8(index * 16 + 3) !== 1) ||
      (kind === 1 && (!(pulses.bytes.getUint8(index * 16 + 15) & 2) || value < 0))
    )
      invalid();
  }
  for (let i = 0; i < pulses.count; i++) {
    if (
      (pulses.bytes.getUint8(i * 16 + 3) === 1 && !((timingKinds[i] ?? 0) & 1)) ||
      (pulses.bytes.getUint8(i * 16 + 15) & 2 && !((timingKinds[i] ?? 0) & 2))
    )
      invalid();
  }
  for (let at = 0; at < densities.bytes.byteLength; at += 16) {
    if (
      densities.bytes.getUint16(at, true) >= links.count ||
      densities.bytes.getUint8(at + 2) > 4 ||
      densities.bytes.getUint8(at + 3) > 3 ||
      densities.bytes.getUint32(at + 4, true) >= classes.count ||
      densities.bytes.getUint8(at + 13) > 1 ||
      densities.bytes.getUint8(at + 14) & ~7 ||
      densities.bytes.getUint8(at + 15)
    )
      invalid();
    nonnegative(densities.bytes.getFloat32(at + 8, true));
  }
  return {
    buffer,
    version: version as DisplayVersion,
    epoch: view.getUint32(12, true),
    sequence: view.getUint32(16, true),
    layoutRevision: view.getUint32(20, true),
    firstTick: view.getUint32(24, true),
    tick: view.getUint32(28, true),
    timeOrigin: view.getFloat64(32, true),
    time: view.getFloat64(40, true),
    costUsdMonth: view.getFloat64(48, true),
    complete: !!(view.getUint32(56, true) & 1),
    overflow: !!(view.getUint32(56, true) & 2),
    parts,
    links,
    classes,
    targets,
    correctness,
    groups,
    pulses,
    timing,
    densities,
  };
}
