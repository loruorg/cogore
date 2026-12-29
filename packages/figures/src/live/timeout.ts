import { TOP } from "../figures/layouts";
import { fill, latency, num, percent } from "../models/format";
import { TIMEOUT_LAYOUT as L, TIMEOUT, timeout } from "../models/timeout";
import {
  attr,
  type Controller,
  type Host,
  Runs,
  seeded,
  slider,
  stageKit,
  type Track,
} from "./core";

const SPEED = 100;
/** Screen seconds for one real second. */
const SCALE = 0.25;
/** Real seconds of the fault, then of the normal time after it. */
const FAULT = 16;
const CALM = 12;
/** Screen seconds between two requests on the screen. */
const EVERY = 0.22;

interface Held {
  left: number;
}

/**
 * The remote API hangs for a while, then works again. Each call to it holds a worker until
 * the timeout stops it (a fast failure) or the API answers. The worker cells show the pool:
 * copper for work, hot for a call that waits. When the pool is full, every request waits,
 * also the ones that do not call the API. Arrow keys or a drag change the timeout.
 */
export default function timeoutLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const cells = Array.from({ length: TIMEOUT.pool }, (_, i) =>
    host.find<SVGPathElement>(`[data-wk="${i}"]`),
  );
  const lamp = host.find<SVGPathElement>('[data-k="service"] [data-lamp]');
  const api = host.find<SVGGElement>('[data-k="api"]');
  const { service: s, api: a } = L;
  const lane = (x0: number, x1: number, y: number): Track =>
    kit.track([
      [x0, y],
      [x1, y],
    ]);
  const ask = lane(33.2, s.x - 1, L.ask);
  const answer = lane(s.x - 1, 33.2, L.answer);
  const call = lane(s.x + s.w + 3.2, a.x - 1, L.call);
  const back = lane(a.x - 1, s.x + s.w + 3.2, L.back);
  const random = seeded(17);
  let reduced = host.reduced();
  let index: number = TIMEOUT.start;
  /** Real seconds into the loop. The loop starts in the middle of a fault, like the still frame. */
  let clock = FAULT / 2;
  /** Workers that wait for the hung API (a fluid count). */
  let waiting = timeout(index).held - timeout(index).other;
  let next = 0;
  let turn = 0;
  let held: Held[] = [];
  const runs = new Runs();

  const paint = (busy: number, hot: number) => {
    const other = timeout(index).other;
    cells.forEach((cell, i) => {
      const slow = i >= other && i < other + hot;
      attr(cell, "data-slow", slow ? "" : null);
      attr(cell, "data-on", !slow && i < busy ? "" : null);
    });
  };

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: TIMEOUT.timeouts.length - 1,
    step: 1,
    value: index,
    text: (value) => latency(timeout(value).ms, host.locale),
    change: (value) => {
      index = value;
    },
  });

  return {
    tick(dt) {
      const model = timeout(index);
      host.say(
        fill(kit.template, {
          timeout: latency(model.ms, host.locale),
          held: num(model.held, host.locale),
          cut: percent(model.cut, host.locale),
        }),
      );
      const room = TIMEOUT.pool - model.other;
      if (reduced) {
        // The still frame: the middle of the fault for this timeout.
        paint(model.other, model.held - model.other);
        attr(lamp, "data-state", model.full ? "hot" : null);
        attr(api, "data-state", "failed");
        kit.pool(true);
        return false;
      }
      const pool = kit.pool(false, 40);
      if (!pool) return false;
      clock = (clock + dt / SCALE) % (FAULT + CALM);
      const fault = clock < FAULT;
      // Little's law in the fault: calls/s x the time each one holds its worker.
      const target = fault
        ? Math.min(room, TIMEOUT.callRate * Math.min(model.ms / 1000, clock))
        : 0;
      waiting += (target - waiting) * Math.min(1, dt / 0.12);
      const full = model.other + waiting >= TIMEOUT.pool - 0.5;
      if (fault) paint(model.other, Math.round(waiting));
      else paint(model.normal, 0);
      attr(lamp, "data-state", full ? "hot" : null);
      attr(api, "data-state", fault ? "failed" : null);

      next -= dt;
      while (next <= 0) {
        next += EVERY;
        const toApi = turn++ % 2 === 0;
        runs.add({
          track: ask,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            if (timeout(index).other + waiting >= TIMEOUT.pool - 0.5) {
              // No free worker: the request waits and the user gives up.
              runs.add({ track: answer, s: 0, back: false, speed: SPEED, tone: "fail" });
              return;
            }
            if (!toApi) {
              runs.add({ track: answer, s: 0, back: false, speed: SPEED, delay: 0.05 });
              return;
            }
            runs.add({
              track: call,
              s: 0,
              back: false,
              speed: SPEED,
              done: () => {
                if (clock < FAULT) {
                  held.push({ left: (timeout(index).ms / 1000) * SCALE * (0.9 + random() * 0.2) });
                  return;
                }
                runs.add({
                  track: back,
                  s: 0,
                  back: false,
                  speed: SPEED,
                  done: () => runs.add({ track: answer, s: 0, back: false, speed: SPEED }),
                });
              },
            });
          },
        });
      }
      held = held.filter((item) => {
        item.left -= dt;
        if (item.left <= 0) {
          // The timeout ends the wait: a fast failure, and the worker is free.
          runs.add({ track: answer, s: 0, back: false, speed: SPEED, tone: "fail" });
          return false;
        }
        if (clock >= FAULT) {
          // The API answers again: the long wait ends late.
          runs.add({
            track: back,
            s: 0,
            back: false,
            speed: SPEED,
            tone: "slow",
            done: () => runs.add({ track: answer, s: 0, back: false, speed: SPEED, tone: "slow" }),
          });
          return false;
        }
        return true;
      });
      runs.step(dt);
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        runs.clear();
        held = [];
      }
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
