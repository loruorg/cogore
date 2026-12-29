import { TOP } from "../figures/layouts";
import { BATCH, batch, inRoute, jobTime, outRoute } from "../models/batch";
import { fill, num } from "../models/format";
import {
  attr,
  type Controller,
  flag,
  follow,
  type Host,
  heat,
  landing,
  Runs,
  slider,
  stageKit,
  type Track,
} from "./core";

const SPEED = 100;
/** Screen seconds a network card needs for one block. */
const SEND = 0.8;
/** Seconds between two marks of one block on its way to the sink. */
const EMIT = 0.2;
/** Seconds the finished job stays before it starts again. */
const HOLD = 1.5;
const LAND = 0.4;

interface Worker {
  phase: "idle" | "in" | "send";
  left: number;
  emit: number;
  warm: number;
}

/**
 * Each worker takes a block from the source (its cell goes dark), sends it through its network
 * card to the sink (marks), and the sink fills one cell. Then it takes the next block. The job
 * ends when the sink is full, and starts again. Arrow keys or a drag land or lift workers.
 */
export default function batchLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const sockets = Array.from({ length: BATCH.sockets }, (_, i) => i);
  const source = Array.from({ length: BATCH.blocks }, (_, i) =>
    host.find<SVGPathElement>(`[data-src="${i}"]`),
  );
  const sink = Array.from({ length: BATCH.blocks }, (_, i) =>
    host.find<SVGPathElement>(`[data-dst="${i}"]`),
  );
  const parts = sockets.map((i) => host.find<SVGGElement>(`[data-k="worker-${i}"]`));
  const lamps = parts.map((part) => part?.querySelector<SVGPathElement>("[data-lamp]") ?? null);
  const ins: Track[] = sockets.map((i) => kit.track(inRoute(i)));
  const outs: Track[] = sockets.map((i) => kit.track(outRoute(i)));
  let reduced = host.reduced();
  let index: number = BATCH.start;
  let count = batch(index).workers;
  const placed = sockets.map((i): number => (i < count ? 1 : 0));
  const workers: Worker[] = sockets.map(() => ({ phase: "idle", left: 0, emit: 0, warm: 0 }));
  const runs = new Runs();
  /** Blocks taken from the source and blocks in the sink. The still frame is the end. */
  let taken: number = BATCH.blocks;
  let filled: number = BATCH.blocks;
  let hold = HOLD;

  const rest = () => {
    runs.clear();
    for (const worker of workers) {
      worker.phase = "idle";
      worker.left = 0;
    }
  };
  const restart = () => {
    rest();
    taken = 0;
    filled = 0;
    for (const cell of source) flag(cell, true);
    for (const cell of sink) flag(cell, false);
  };
  const end = () => {
    rest();
    taken = filled = BATCH.blocks;
    hold = HOLD;
    for (const cell of source) flag(cell, false);
    for (const cell of sink) flag(cell, true);
  };

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: BATCH.workers.length - 1,
    step: 1,
    value: index,
    text: (value) => num(batch(value).workers, host.locale),
    change: (value) => {
      index = value;
      count = batch(index).workers;
      // A new crew starts the job again, so its time shows from the start.
      if (reduced) end();
      else restart();
    },
  });

  const run = (dt: number) => {
    if (filled >= BATCH.blocks && !runs.items.length) {
      hold -= dt;
      if (hold <= 0) restart();
    }
    workers.forEach((worker, i) => {
      if (i >= count || (placed[i] as number) < 1) return;
      if (worker.phase === "idle" && taken < BATCH.blocks) {
        flag(source[taken], false);
        taken += 1;
        worker.phase = "in";
        runs.add({
          track: ins[i] as Track,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            worker.phase = "send";
            worker.left = SEND;
            worker.emit = 0;
          },
        });
      } else if (worker.phase === "send") {
        worker.left -= dt;
        worker.emit -= dt;
        if (worker.left <= 0) {
          worker.phase = "idle";
          // The last mark of a block fills the next sink cell when it lands.
          runs.add({
            track: outs[i] as Track,
            s: 0,
            back: false,
            speed: SPEED,
            done: () => {
              flag(sink[filled], true);
              filled += 1;
              if (filled >= BATCH.blocks) hold = HOLD;
            },
          });
        } else if (worker.emit <= 0) {
          worker.emit += EMIT;
          runs.add({ track: outs[i] as Track, s: 0, back: false, speed: SPEED });
        }
      }
    });
    runs.step(dt);
  };

  return {
    tick(dt) {
      const model = batch(index);
      host.say(
        fill(kit.template, {
          workers: fill(kit.word(model.workers === 1 ? "worker" : "workers"), {
            n: num(model.workers, host.locale),
          }),
          time: jobTime(model.seconds, host.locale),
          card: num(BATCH.cardMbps, host.locale),
        }),
      );
      let settling = false;
      parts.forEach((part, i) => {
        const target = i < count ? 1 : 0;
        const now = placed[i] as number;
        const value = reduced
          ? target
          : Math.min(1, Math.max(0, now + Math.sign(target - now) * (dt / LAND)));
        placed[i] = value;
        if (value !== target) settling = true;
        if (part) landing(host.cam, part, value);
      });
      const pool = kit.pool(reduced, 40);
      if (pool) run(dt);
      workers.forEach((worker, i) => {
        const busy = !reduced && worker.phase !== "idle";
        worker.warm = reduced ? 0 : follow(worker.warm, busy ? 0.7 : 0, dt, 0.25);
        heat(parts[i] ?? null, worker.warm);
        attr(lamps[i], "data-state", busy ? null : "idle");
      });
      if (!pool) return settling;
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) end();
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
