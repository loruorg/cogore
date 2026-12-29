import { TOP } from "../figures/layouts";
import { fill, latency, num, percent } from "../models/format";
import { VALVE_LAYOUT as L, VALVE, valve, valveRoutes } from "../models/valve";
import {
  attr,
  type Controller,
  flag,
  follow,
  type Host,
  landing,
  offset,
  slider,
  stageKit,
  type Track,
} from "./core";

const SPEED = 80;
/** Visual rates: six jobs in for every five out, like 1,200 and 1,000 jobs/s. */
const IN = 1 / 6;
const OUT = 1 / 5;
/** Seconds to fill one module. */
const FILL = 1.4;
const LAND = 0.4;

interface Job {
  leg: "feed" | "gate" | "back" | "out";
  s: number;
  worker: number;
}

/**
 * Backpressure: jobs arrive faster than the workers take them. The buffer fills, then the
 * valve closes for every job it cannot hold, and that job turns back. Arrow keys or a drag
 * change the buffer: more modules, the same share turned away, a longer wait.
 */
export default function valveLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const modules = [0, 1, 2, 3].map((k) => host.find<SVGGElement>(`[data-k="module-${k}"]`));
  const cells = [0, 1, 2, 3].map((k) => host.all<SVGPathElement>(`[data-q="m${k}"]`));
  const gate = host.find<SVGGElement>('[data-k="gate"]');
  const { producer, gate: g, buffer } = L;
  const feed = kit.track([
    [producer.x + producer.w + 3.2, L.lane],
    [g.x - 1, L.lane],
  ]);
  const inner = kit.track([
    [g.x - 1, L.lane],
    [buffer.x - 3.2, L.lane],
  ]);
  const routes: Track[] = valveRoutes().map((route) => kit.track(route));
  let reduced = host.reduced();
  let index: number = VALVE.start;
  let count = valve(index).modules;
  /** Waiting jobs, in cells. The static frame is full. */
  let held = count * VALVE.cells;
  const placed: number[] = [0, 1, 2, 3].map((k) => (k < count ? 1 : 0));
  let jobs: Job[] = [];
  let nextIn = 0;
  let nextOut = 0.1;
  let arrivals = 0;
  let shut = 1;
  let closed = 0;
  let turn = 0;

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: VALVE.sizes.length - 1,
    step: 1,
    value: index,
    text: (value) => num(valve(value).size, host.locale),
    change: (value) => {
      index = value;
      count = valve(index).modules;
      held = Math.min(held, count * VALVE.cells);
    },
  });

  return {
    tick(dt) {
      const room = count * VALVE.cells;
      if (reduced) held = room;
      let settling = false;
      modules.forEach((part, k) => {
        const target = k < count ? 1 : 0;
        const value = reduced
          ? target
          : Math.min(
              1,
              Math.max(
                0,
                (placed[k] as number) + Math.sign(target - (placed[k] as number)) * (dt / LAND),
              ),
            );
        placed[k] = value;
        if (value !== target) settling = true;
        if (part) landing(host.cam, part, value);
      });
      const lit = Math.round(held);
      cells.forEach((list, k) => {
        list.forEach((cell, i) => {
          flag(cell, k * VALVE.cells + i < lit);
        });
      });
      const model = valve(index);
      host.say(
        fill(kit.template, {
          size: num(model.size, host.locale),
          wait: latency(model.waitMs, host.locale),
          rejected: percent(model.rejected, host.locale),
        }),
      );
      const full = held >= room - 0.5;
      shut = reduced ? (full ? 1 : 0) : follow(shut, closed > 0 ? 1 : 0, dt, 0.06);
      attr(gate, "transform", shut > 0.999 ? null : offset(host.cam, [0, -8 * (1 - shut), 0]));
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      closed = Math.max(0, closed - dt);
      nextIn -= dt;
      while (nextIn <= 0) {
        nextIn += IN;
        jobs.push({ leg: "feed", s: 0, worker: 0 });
      }
      // Below full, the buffer grows by the extra jobs: one module in FILL seconds.
      if (!full) held = Math.min(room, held + (VALVE.cells / FILL) * dt);
      nextOut -= dt;
      while (nextOut <= 0) {
        nextOut += OUT;
        jobs.push({ leg: "out", s: 0, worker: turn++ % routes.length });
      }
      jobs = jobs.filter((job) => {
        const track =
          job.leg === "feed" || job.leg === "back"
            ? feed
            : job.leg === "gate"
              ? inner
              : (routes[job.worker] as Track);
        job.s += (SPEED * dt) / Math.max(1, track.length);
        if (job.s < 1) return true;
        if (job.leg === "feed") {
          arrivals += 1;
          // Full: one job in six finds no room, the valve closes and it turns back.
          if (full && arrivals % 6 === 0) {
            closed = 0.35;
            job.leg = "back";
          } else job.leg = "gate";
          job.s = 0;
          return true;
        }
        return false;
      });
      pool.begin();
      for (const job of jobs) {
        if (job.leg === "back") {
          const [x, y, a] = feed.at(1 - job.s);
          pool.draw(x, y, a + 180, true, "fail");
          continue;
        }
        const track =
          job.leg === "feed" ? feed : job.leg === "gate" ? inner : (routes[job.worker] as Track);
        const [x, y, a] = track.at(job.s);
        pool.draw(x, y, a);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) jobs = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
