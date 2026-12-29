import { TOP } from "../figures/layouts";
import {
  callsText,
  directFails,
  ENVELOPE,
  envelope,
  envelopeRoutes,
  STILL_AGE,
} from "../models/envelope";
import { fill, num } from "../models/format";
import {
  attr,
  type Controller,
  control,
  flag,
  follow,
  type Host,
  heat,
  Runs,
  stageKit,
} from "./core";

const SPEED = 100;
/** Screen seconds between two record marks. */
const EVERY = 0.35;
/** Screen seconds one data key lasts (its 5 minutes). */
const TTL = 6;
/** Empty cells ahead of the write position in the store. */
const GAP = 2;

/**
 * Envelope keys: each record seals in the service with the cached data key and goes to the
 * store, where its cell gets a gold seal. When the key's age bar is full, one call fetches a
 * new data key. Each record calls: every record goes to the key service and back, it heats,
 * and every second call is throttled: that record fails. A tap, Space or Enter switches.
 */
export default function envelopeLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const keyCells = Array.from({ length: ENVELOPE.slots }, (_, s) =>
    host.find<SVGPathElement>(`[data-dk="${s}"]`),
  );
  const ageCells = Array.from({ length: ENVELOPE.slots }, (_, s) =>
    Array.from({ length: ENVELOPE.ages }, (_, c) =>
      host.find<SVGPathElement>(`[data-ag="${s}-${c}"]`),
    ),
  );
  const records = Array.from({ length: ENVELOPE.cells }, (_, k) =>
    host.find<SVGPathElement>(`[data-rec="${k}"]`),
  );
  const keys = host.find<SVGGElement>('[data-k="keys"]');
  const lamp = keys?.querySelector<SVGPathElement>("[data-lamp]") ?? null;
  const r = envelopeRoutes();
  const input = kit.track(r.input);
  const call = kit.track(r.call);
  const answer = kit.track(r.answer);
  const write = kit.track(r.write);
  let reduced = host.reduced();
  let on: boolean = ENVELOPE.start;
  let slot = 0;
  let age = STILL_AGE / ENVELOPE.ages;
  let fetching = false;
  const old = new Array<boolean>(ENVELOPE.slots).fill(false);
  /** Store cells: 0 empty, 1 sealed, 2 failed. */
  const cells = new Array<number>(ENVELOPE.cells).fill(1);
  let cursor = 0;
  let calls = 0;
  let clock = 0;
  let warm = on ? 0 : 1;
  const runs = new Runs();

  const still = () => {
    runs.clear();
    slot = 0;
    age = STILL_AGE / ENVELOPE.ages;
    fetching = false;
    old.fill(false);
    cursor = 0;
    for (let k = 0; k < cells.length; k++) cells[k] = on || !directFails(k) ? 1 : 2;
  };
  const toggle = () => {
    on = !on;
    still();
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      toggle();
      return true;
    },
    toggle,
  );
  const store = (state: number) => {
    cells[cursor] = state;
    for (let g = 1; g <= GAP; g++) cells[(cursor + g) % cells.length] = 0;
    cursor = (cursor + 1) % cells.length;
  };
  const seal = () =>
    runs.add({ track: write, s: 0, back: false, speed: SPEED, tone: "seal", done: () => store(1) });
  const arrive = () => {
    if (on) {
      seal();
      return;
    }
    // Every record calls the key service; every second call is over the limit.
    const throttled = calls++ % 2 === 1;
    runs.add({
      track: call,
      s: 0,
      back: false,
      speed: SPEED,
      done: () =>
        runs.add({
          track: answer,
          s: 0,
          back: true,
          speed: SPEED,
          ...(throttled ? { tone: "fail" } : {}),
          done: throttled ? () => store(2) : seal,
        }),
    });
  };
  const rotate = () => {
    old[slot] = true;
    slot = (slot + 1) % ENVELOPE.slots;
    old[slot] = false;
    age = 0;
    fetching = false;
  };

  return {
    tick(dt) {
      const model = envelope(on);
      host.say(
        fill(kit.template, {
          mode: kit.word(model.mode),
          calls: callsText(model.calls, host.locale),
          limit: num(ENVELOPE.limit, host.locale),
        }),
      );
      attr(host.stage, "aria-checked", String(on));
      warm = reduced ? (on ? 0 : 1) : follow(warm, on ? 0 : 1, dt, 0.5);
      heat(keys, warm);
      attr(lamp, "data-state", on ? null : "hot");
      const pool = kit.pool(reduced, 32);
      if (pool) {
        clock -= dt;
        while (clock <= 0) {
          clock += EVERY;
          runs.add({ track: input, s: 0, back: false, speed: SPEED, done: arrive });
        }
        if (on) {
          age = Math.min(1, age + dt / TTL);
          if (age >= 1 && !fetching) {
            fetching = true;
            runs.add({
              track: call,
              s: 0,
              back: false,
              speed: SPEED,
              done: () =>
                runs.add({
                  track: answer,
                  s: 0,
                  back: true,
                  speed: SPEED,
                  tone: "seal",
                  done: rotate,
                }),
            });
          }
        }
        runs.step(dt);
      }
      const lit = Math.floor(age * ENVELOPE.ages + 1e-9);
      keyCells.forEach((cell, s) => {
        flag(cell, on && s === slot);
        attr(cell, "data-old", on && old[s] ? "" : null);
        ageCells[s]?.forEach((ageCell, c) => {
          flag(ageCell, on && s === slot && c < lit);
        });
      });
      records.forEach((cell, k) => {
        flag(cell, cells[k] === 1);
        attr(cell, "data-fail", cells[k] === 2 ? "" : null);
      });
      if (!pool) return warm !== (on ? 0 : 1);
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
      release();
      kit.restore();
    },
  };
}
