import { TOP } from "../figures/layouts";
import { fill, latency, num, percent } from "../models/format";
import { TAIL_LAYOUT as L, laneRoute, slowPage, stillSlow, TAIL, tail } from "../models/tail";
import { attr, type Controller, type Host, Runs, seeded, slider, stageKit } from "./core";

const SPEED = 110;
/** Screen seconds of a fast call and of a slow one. */
const FAST = [0.25, 0.6] as const;
const SLOW = 2.2;

interface Call {
  left: number;
  slow: boolean;
  done: boolean;
}

/**
 * A page asks the page server; it sends one call per cell to the service and waits until
 * the last call answers. One call in a hundred is slow: its cell stays hot and the page waits
 * for it. The recorder keeps the last 20 pages. Arrow keys or a drag change the calls per page.
 */
export default function tailLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const cells = Array.from({ length: TAIL.grid * TAIL.grid }, (_, i) =>
    host.find<SVGPathElement>(`[data-call="${i}"]`),
  );
  const pages = Array.from({ length: TAIL.pages }, (_, k) =>
    host.find<SVGPathElement>(`[data-pg="${k}"]`),
  );
  const lamp = host.find<SVGPathElement>('[data-k="page"] [data-lamp]');
  const { page, recorder } = L;
  const mid = page.x + page.w / 2 - 2;
  const ask = kit.track([
    [33.2, L.ask],
    [page.x - 1, L.ask],
  ]);
  const answer = kit.track([
    [page.x - 1, L.answer],
    [33.2, L.answer],
  ]);
  const record = kit.track([
    [mid, page.y + page.d + 3.2],
    [mid, recorder.y - 1],
  ]);
  const lanes = Array.from({ length: L.lanes }, (_, k) => kit.track(laneRoute(k)));
  const random = seeded(41);
  let reduced = host.reduced();
  let index: number = TAIL.start;
  let calls: Call[] = [];
  let open = 0;
  let cursor = 0;
  /** Page states in the recorder: true slow, false fast. */
  const kept: (boolean | null)[] = pages.map((_, k) => slowPage(k, tail(index).slowPages));
  const runs = new Runs();

  const still = () => {
    const model = tail(index);
    const slow = stillSlow(model.calls);
    cells.forEach((cell, i) => {
      attr(cell, "data-on", null);
      attr(cell, "data-done", i < model.calls && i !== slow ? "" : null);
      attr(cell, "data-slow", i === slow ? "" : null);
    });
    pages.forEach((_, k) => {
      kept[k] = slowPage(k, model.slowPages);
    });
    calls = [];
    runs.clear();
    open = 0;
  };

  const send = () => {
    runs.add({
      track: ask,
      s: 0,
      back: false,
      speed: SPEED,
      done: () => {
        const n = tail(index).calls;
        calls = Array.from({ length: n }, () => {
          const slow = random() < TAIL.slowShare;
          return {
            slow,
            done: false,
            left: slow ? SLOW : FAST[0] + random() * (FAST[1] - FAST[0]),
          };
        });
        open = n;
        cells.forEach((cell, i) => {
          attr(cell, "data-done", null);
          attr(cell, "data-slow", null);
          attr(cell, "data-on", i < n ? "" : null);
        });
        for (const lane of lanes.slice(0, Math.ceil(n / 20)))
          runs.add({ track: lane, s: 0, back: false, speed: SPEED });
      },
    });
  };

  const finish = () => {
    const slow = calls.some((call) => call.slow);
    runs.add({ track: answer, s: 0, back: false, speed: SPEED, tone: slow ? "slow" : "" });
    runs.add({
      track: record,
      s: 0,
      back: false,
      speed: SPEED,
      tone: slow ? "slow" : "",
      done: () => {
        kept[cursor] = slow;
        cursor = (cursor + 1) % TAIL.pages;
      },
    });
    send();
  };

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: TAIL.calls.length - 1,
    step: 1,
    value: index,
    text: (value) => num(tail(value).calls, host.locale),
    change: (value) => {
      index = value;
      if (reduced) still();
    },
  });

  return {
    tick(dt) {
      const model = tail(index);
      host.say(
        fill(kit.template, {
          calls: num(model.calls, host.locale),
          share: percent(model.slowPages, host.locale),
          slow: latency(model.slowMs, host.locale),
        }),
      );
      pages.forEach((cell, k) => {
        const state = kept[k];
        attr(cell, "data-on", state === false ? "" : null);
        attr(cell, "data-slow", state ? "" : null);
      });
      const pool = kit.pool(reduced, 40);
      if (!pool) {
        attr(lamp, "data-state", null);
        return false;
      }
      if (!runs.items.length && !open) send();
      for (let i = 0; i < calls.length; i++) {
        const call = calls[i] as Call;
        if (call.done) continue;
        call.left -= dt;
        if (call.left > 0) continue;
        call.done = true;
        open -= 1;
        attr(cells[i], "data-on", null);
        attr(cells[i], "data-done", "");
        attr(cells[i], "data-slow", null);
        if (i % 20 === 0 || open === 0)
          runs.add({ track: lanes[Math.floor(i / 20)] ?? ask, s: 0, back: true, speed: SPEED });
        if (open === 0) finish();
      }
      // A slow call that still runs shows hot; the page lamp waits with it.
      let waiting = false;
      calls.forEach((call, i) => {
        if (call.slow && !call.done) {
          waiting = true;
          attr(cells[i], "data-on", null);
          attr(cells[i], "data-slow", "");
        }
      });
      attr(lamp, "data-state", waiting ? "hot" : null);
      runs.step(dt);
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) still();
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
