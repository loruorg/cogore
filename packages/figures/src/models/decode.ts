/**
 * Inference: each decode step reads all model weights from memory once, then makes one token
 * for every request in the batch. The read takes the same time for any batch; each request
 * adds a little compute. step = 8 ms + 0.15 ms x batch. A bigger batch gives more tokens per
 * second, and each answer takes longer: batch 32 makes 2,500 tokens/s, and a 200 token
 * answer takes 2.6 s.
 */
export const DECODE = {
  batches: [1, 4, 16, 32, 64] as const,
  start: 3,
  /** The weight read of one step. */
  readMs: 8,
  /** Compute per request in the batch, per step. */
  perRequestMs: 0.15,
  answerTokens: 200,
  /** Request slots on the tray: a grid of 8 x 8. */
  grid: 8,
  /** Cells of the token strip: the answer of one request, one cell per step. */
  strip: 16,
  /** Bus lanes from the die to the tray: one for every two rows of slots. */
  lanes: 4,
} as const;

export function decode(index: number) {
  const i = Math.max(0, Math.min(DECODE.batches.length - 1, index));
  const batch = DECODE.batches[i] ?? 32;
  const stepMs = DECODE.readMs + DECODE.perRequestMs * batch;
  return {
    batch,
    stepMs,
    tokensPerSecond: (batch * 1000) / stepMs,
    answerMs: DECODE.answerTokens * stepMs,
    /** Share of the step the die computes; the rest it waits for the weights. */
    compute: (DECODE.perRequestMs * batch) / stepMs,
  };
}

/** The heat value the live code writes for a share (the same steps as `heat`). */
export function heatText(value: number): string {
  return (Math.round(Math.max(0, Math.min(1, value)) * 25) / 25).toFixed(2);
}

/** World layout: a GPU package with four memory stacks, the batch tray, the token strip. */
export const DECODE_LAYOUT = {
  board: { w: 224, d: 106 },
  substrate: { x: 12, y: 14, w: 80, d: 80, h: 2.5 },
  die: { x: 32, y: 40, w: 40, d: 28, h: 2 },
  /** Memory stacks: two behind the die, two in front. */
  stacks: [
    { x: 33, y: 20 },
    { x: 55, y: 20 },
    { x: 33, y: 76 },
    { x: 55, y: 76 },
  ] as const,
  stack: { w: 16, d: 12, plates: 4, plate: 1.2 },
  tray: { x: 118, y: 22, w: 50, d: 50 },
  strip: { x: 112, y: 86, w: 94, d: 10 },
  /** Lane rows where the bus leaves the die. */
  bus: [47, 51, 55, 59] as const,
  /** The x of the link from the tray to the strip. */
  link: 128,
} as const;

/** Top of the substrate, where the stacks and the die stand. */
export const SUBSTRATE_TOP = DECODE_LAYOUT.substrate.h;

/** Plan position of request slot i on the tray (row-major from the back left). */
export function slotCell(i: number): { x: number; y: number; size: number } {
  const { tray } = DECODE_LAYOUT;
  const pitch = (tray.w - 8) / DECODE.grid;
  const col = i % DECODE.grid;
  const row = Math.floor(i / DECODE.grid);
  return { x: tray.x + 4 + col * pitch, y: tray.y + 4 + row * pitch, size: pitch - 1 };
}

/** Plan position of token cell k on the strip. */
export function stripCell(k: number): { x: number; y: number; w: number; d: number } {
  const { strip } = DECODE_LAYOUT;
  const pitch = (strip.w - 6) / DECODE.strip;
  return { x: strip.x + 3 + k * pitch, y: strip.y + 2, w: pitch - 1, d: strip.d - 4 };
}

/** The y where lane k meets the tray: between the two rows it serves. */
export function laneEnd(k: number): number {
  const { tray } = DECODE_LAYOUT;
  const pitch = (tray.w - 8) / DECODE.grid;
  return tray.y + 4 + (2 * k + 1) * pitch;
}

/** The board route of lane k: from the substrate edge to the tray, at 0 and 45 degrees. */
export function decodeLane(k: number): [number, number][] {
  const { substrate, tray, bus } = DECODE_LAYOUT;
  const from = bus[k] ?? 47;
  const to = laneEnd(k);
  const x0 = substrate.x + substrate.w - 0.5;
  const x1 = tray.x - 3.2;
  const dy = Math.abs(to - from);
  const knee = (x0 + x1) / 2 - dy / 2;
  return dy < 0.01
    ? [
        [x0, from],
        [x1, to],
      ]
    : [
        [x0, from],
        [knee, from],
        [knee + dy, to],
        [x1, to],
      ];
}

/** The route of the weights from stack s into the die, on the substrate (along y). */
export function weightRoute(s: number): [number, number][] {
  const { stacks, stack, die } = DECODE_LAYOUT;
  const at = stacks[s] ?? stacks[0];
  const x = at.x + stack.w / 2;
  const back = at.y < die.y;
  return back
    ? [
        [x, at.y + stack.d],
        [x, die.y],
      ]
    : [
        [x, at.y],
        [x, die.y + die.d],
      ];
}

/** Lane index of request slot i, and the lanes a batch uses. */
export const slotLane = (i: number) => Math.floor(i / (2 * DECODE.grid));
export const usedLanes = (batch: number) => Math.ceil(batch / (2 * DECODE.grid));
