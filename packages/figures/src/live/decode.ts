import { TOP } from "../figures/layouts";
import {
  DECODE,
  decode,
  decodeLane,
  DECODE_LAYOUT as L,
  SUBSTRATE_TOP,
  usedLanes,
  weightRoute,
} from "../models/decode";
import { fill, latency, num } from "../models/format";
import {
  attr,
  type Controller,
  flag,
  type Host,
  heat,
  MarkPool,
  Runs,
  slider,
  stageKit,
  Track,
} from "./core";

/** Screen seconds per model millisecond: batch 1 steps every 0.49 s, batch 64 every 1.06 s. */
const K = 0.06;
const SPEED = 110;
/** Seconds a slot shows its new token. */
const FLASH = 0.18;
/** Tokens the full strip waits before the next answer starts. */
const HOLD = 2;
const SLOTS = DECODE.grid * DECODE.grid;
const PER_LANE = 2 * DECODE.grid;

/**
 * Each step, marks run from every memory stack into the die (the weights, the same for any
 * batch), then one token goes to each request in the batch: its slot flashes. The first
 * request's answer grows on the token strip. A bigger batch makes each step longer.
 * Arrow keys or a drag change the batch.
 */
export default function decodeLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const slots = Array.from({ length: SLOTS }, (_, i) =>
    host.find<SVGPathElement>(`[data-slot="${i}"]`),
  );
  const cells = Array.from({ length: DECODE.strip }, (_, k) =>
    host.find<SVGPathElement>(`[data-tk="${k}"]`),
  );
  const die = host.find<SVGGElement>('[data-k="die"]');
  const gpuLayer = host.find<SVGGElement>('[data-k="gpu-marks"]');
  const z = TOP + SUBSTRATE_TOP + 0.3;
  const onSubstrate = (points: readonly (readonly [number, number])[]) =>
    new Track(
      host.cam,
      points.map(([x, y]) => [x, y, z] as const),
    );
  const weights = L.stacks.flatMap((_, s) =>
    [-4.5, 0, 4.5].map((dx) => onSubstrate(weightRoute(s).map(([x, y]) => [x + dx, y] as const))),
  );
  const outs = L.bus.map((y) =>
    onSubstrate([
      [L.die.x + L.die.w, y],
      [L.substrate.x + L.substrate.w - 0.5, y],
    ]),
  );
  const lanes = Array.from({ length: DECODE.lanes }, (_, k) => kit.track(decodeLane(k)));
  const link = kit.track([
    [L.link, L.tray.y + L.tray.d + 3.2],
    [L.link, L.strip.y - 1],
  ]);
  let reduced = host.reduced();
  let index: number = DECODE.start;
  let clock = Number.POSITIVE_INFINITY;
  let first = true;
  /** Lit cells of the strip; the still frame shows a finished answer. */
  let answer: number = DECODE.strip;
  let hold = 0;
  const flashes = new Array<number>(DECODE.lanes).fill(0);
  const shown = new Array<boolean>(DECODE.lanes).fill(false);
  let shownBatch = -1;
  let shownAnswer = -1;
  const gpu = new Runs();
  const board = new Runs();
  let gpuPool: MarkPool | null = null;

  const token = () => {
    if (answer < DECODE.strip) answer += 1;
    else if (++hold > HOLD) {
      answer = 1;
      hold = 0;
    }
  };
  const arrive = (k: number) => {
    flashes[k] = FLASH;
    if (k === 0) board.add({ track: link, s: 0, back: false, speed: SPEED, done: token });
  };
  const step = (batch: number) => {
    const read = DECODE.readMs * K;
    for (const track of weights) gpu.add({ track, s: 0, back: false, speed: track.length / read });
    // The tokens of the step that just ended leave the die while the next read runs.
    if (first) {
      first = false;
      return;
    }
    for (let k = 0; k < usedLanes(batch); k++) {
      const lane = lanes[k] as Track;
      gpu.add({
        track: outs[k] as Track,
        s: 0,
        back: false,
        speed: SPEED,
        done: () =>
          board.add({ track: lane, s: 0, back: false, speed: SPEED, done: () => arrive(k) }),
      });
    }
  };
  const still = () => {
    gpu.clear();
    board.clear();
    flashes.fill(0);
    answer = DECODE.strip;
    hold = 0;
    first = true;
    clock = Number.POSITIVE_INFINITY;
    if (gpuPool && gpuLayer) gpuLayer.replaceChildren();
    gpuPool = null;
  };

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: DECODE.batches.length - 1,
    step: 1,
    value: index,
    text: (value) => num(decode(value).batch, host.locale),
    change: (value) => {
      index = value;
    },
  });

  return {
    tick(dt) {
      const model = decode(index);
      host.say(
        fill(kit.template, {
          batch: num(model.batch, host.locale),
          rate: num(model.tokensPerSecond, host.locale),
          time: latency(model.answerMs, host.locale),
        }),
      );
      heat(die, model.compute);
      if (shownBatch !== model.batch) {
        shownBatch = model.batch;
        slots.forEach((slot, i) => {
          flag(slot, i < model.batch);
          attr(slot, "data-tok", null);
        });
        shown.fill(false);
      }
      const pool = kit.pool(reduced, 24);
      if (!pool) still();
      else {
        gpuPool ??= gpuLayer ? new MarkPool(gpuLayer, 32) : null;
        clock += dt;
        const period = model.stepMs * K;
        if (clock >= period) {
          clock -= period;
          if (clock > period) clock = 0;
          step(model.batch);
        }
        for (let k = 0; k < flashes.length; k++)
          flashes[k] = Math.max(0, (flashes[k] as number) - dt);
        gpu.step(dt);
        board.step(dt);
      }
      // A slot shows its token while its lane flashes.
      for (let k = 0; k < DECODE.lanes; k++) {
        const on = (flashes[k] as number) > 0;
        if (on === shown[k]) continue;
        shown[k] = on;
        for (let i = k * PER_LANE; i < (k + 1) * PER_LANE; i++)
          attr(slots[i], "data-tok", on && i < model.batch ? "" : null);
      }
      if (shownAnswer !== answer) {
        shownAnswer = answer;
        cells.forEach((cell, k) => {
          flag(cell, k < answer);
        });
      }
      if (!pool) return false;
      pool.begin();
      board.draw(pool);
      pool.end();
      if (gpuPool) {
        gpuPool.begin();
        gpu.draw(gpuPool);
        gpuPool.end();
      }
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) still();
    },
    destroy() {
      control.release();
      kit.restore();
      gpuLayer?.replaceChildren();
    },
  };
}
