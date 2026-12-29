import { TOP } from "../figures/layouts";
import { cardIn, cardOut, EMBED, embed, embedTime } from "../models/embed";
import { fill, num } from "../models/format";
import {
  attr,
  type Controller,
  control,
  flag,
  follow,
  type Host,
  heat,
  landing,
  Runs,
  stageKit,
  type Track,
} from "./core";

const SPEED = 100;
/** Screen seconds a card needs for one cell at batch 64; batch 1 takes 4.7 times longer. */
const SEND = 0.6;
const EMIT = 0.2;
/** Seconds the finished job stays before it starts again. */
const HOLD = 1.5;
const LAND = 0.4;

interface Card {
  phase: "idle" | "in" | "send";
  left: number;
  emit: number;
}

/**
 * Each card takes a cell of items from the queue, embeds it, and sends the results to the
 * store, which fills. Batch 64 keeps the die busy (warm) and fast; batch 1 leaves it mostly
 * waiting. Arrow keys land or lift cards; a tap, Space or Enter changes the batch. A change
 * starts the job again, so its time shows from the start.
 */
export default function embedLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const slots = Array.from({ length: EMBED.slots }, (_, i) => i);
  const queue = Array.from({ length: EMBED.cells }, (_, k) =>
    host.find<SVGPathElement>(`[data-eq="${k}"]`),
  );
  const store = Array.from({ length: EMBED.cells }, (_, k) =>
    host.find<SVGPathElement>(`[data-es="${k}"]`),
  );
  const parts = slots.map((i) => host.find<SVGGElement>(`[data-k="card-${i}"]`));
  const ins: Track[] = slots.map((i) => kit.track(cardIn(i)));
  const outs: Track[] = slots.map((i) => kit.track(cardOut(i)));
  const fastest = embed(0, 1).perGpu;
  let reduced = host.reduced();
  let gpuIndex: number = EMBED.start;
  let batchIndex: number = EMBED.batch;
  let model = embed(gpuIndex, batchIndex);
  const placed = slots.map((i): number => (i < model.gpus ? 1 : 0));
  let warm = model.busy;
  const cards: Card[] = slots.map(() => ({ phase: "idle", left: 0, emit: 0 }));
  const runs = new Runs();
  /** Cells taken from the queue and cells in the store. The still frame is the end. */
  let taken: number = EMBED.cells;
  let filled: number = EMBED.cells;
  let hold = HOLD;

  const rest = () => {
    runs.clear();
    for (const card of cards) card.phase = "idle";
  };
  const restart = () => {
    rest();
    taken = filled = 0;
    for (const cell of queue) flag(cell, true);
    for (const cell of store) flag(cell, false);
  };
  const end = () => {
    rest();
    taken = filled = EMBED.cells;
    hold = HOLD;
    for (const cell of queue) flag(cell, false);
    for (const cell of store) flag(cell, true);
  };
  const changed = () => {
    model = embed(gpuIndex, batchIndex);
    if (reduced) end();
    else restart();
  };
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        batchIndex = batchIndex ? 0 : 1;
        changed();
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      const next = Math.min(EMBED.gpus.length - 1, Math.max(0, gpuIndex + delta));
      if (next !== gpuIndex) {
        gpuIndex = next;
        changed();
      }
      return true;
    },
    () => {
      batchIndex = batchIndex ? 0 : 1;
      changed();
    },
  );

  const run = (dt: number) => {
    if (filled >= EMBED.cells && !runs.items.length) {
      hold -= dt;
      if (hold <= 0) restart();
    }
    const send = (SEND * fastest) / model.perGpu;
    cards.forEach((card, i) => {
      if (i >= model.gpus || (placed[i] as number) < 1) return;
      if (card.phase === "idle" && taken < EMBED.cells) {
        flag(queue[taken], false);
        taken += 1;
        card.phase = "in";
        runs.add({
          track: ins[i] as Track,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            card.phase = "send";
            card.left = send;
            card.emit = 0;
          },
        });
      } else if (card.phase === "send") {
        card.left -= dt;
        card.emit -= dt;
        if (card.left <= 0) {
          card.phase = "idle";
          runs.add({
            track: outs[i] as Track,
            s: 0,
            back: false,
            speed: SPEED,
            done: () => {
              flag(store[filled], true);
              filled += 1;
              if (filled >= EMBED.cells) hold = HOLD;
            },
          });
        } else if (card.emit <= 0) {
          card.emit += EMIT;
          runs.add({ track: outs[i] as Track, s: 0, back: false, speed: SPEED });
        }
      }
    });
    runs.step(dt);
  };

  return {
    tick(dt) {
      host.say(
        fill(kit.template, {
          gpus: fill(kit.word(model.gpus === 1 ? "gpu" : "gpus"), {
            n: num(model.gpus, host.locale),
          }),
          batch: num(model.batch, host.locale),
          time: embedTime(model.seconds, host.locale),
          cost: num(model.cost, host.locale, 1),
        }),
      );
      attr(
        host.stage,
        "aria-description",
        `${num(model.gpus, host.locale)}, ${num(model.batch, host.locale)}`,
      );
      warm = reduced ? model.busy : follow(warm, model.busy, dt, 0.4);
      let settling = warm !== model.busy;
      parts.forEach((part, i) => {
        const target = i < model.gpus ? 1 : 0;
        const now = placed[i] as number;
        const value = reduced
          ? target
          : Math.min(1, Math.max(0, now + Math.sign(target - now) * (dt / LAND)));
        placed[i] = value;
        if (value !== target) settling = true;
        if (part) {
          landing(host.cam, part, value);
          heat(part, warm);
        }
      });
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      run(dt);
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
      release();
      host.stage.removeAttribute("aria-description");
      kit.restore();
    },
  };
}
