import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import { differs, featureOf, inOutage, pointerX, SKEW, skew, skewRoutes } from "../models/skew";
import {
  attr,
  type Controller,
  control,
  flag,
  follow,
  type Host,
  offset,
  Runs,
  stageKit,
} from "./core";

const SPEED = 100;
/** Screen seconds between two events. */
const EVERY = 0.6;
/** Seconds a reader needs for one log cell, and for one cell of a replay. */
const READ = 0.3;
const REPLAY = 0.14;
/** Seconds a feature cell shows its update; the model reads every this many seconds. */
const HIT = 0.3;
const LOOK = 1.1;

/**
 * Events update one feature each. Two write paths: each event goes to both stores; in the
 * outage the serving write is lost (fail) and that served feature differs (hot), with no
 * error at the model. One change feed: events go into the log; each reader follows it with
 * its pointer. In the outage the serving reader waits at its saved position, then replays the
 * backlog, so nothing differs. A tap, Space or Enter switches.
 */
export default function skewLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const cells = Array.from({ length: SKEW.cells }, (_, k) =>
    host.find<SVGPathElement>(`[data-lc="${k}"]`),
  );
  const train = Array.from({ length: SKEW.features }, (_, f) =>
    host.find<SVGPathElement>(`[data-ft="${f}"]`),
  );
  const serve = Array.from({ length: SKEW.features }, (_, f) =>
    host.find<SVGPathElement>(`[data-fs="${f}"]`),
  );
  const pointers = {
    t: host.find<SVGGElement>('[data-k="ptr-t"]'),
    s: host.find<SVGGElement>('[data-k="ptr-s"]'),
  };
  const r = skewRoutes();
  const toTraining = kit.track(r.toTraining);
  const toServing = kit.track(r.toServing);
  const toFeed = kit.track(r.toFeed);
  const trainingReader = kit.track(r.trainingReader);
  const servingReader = kit.track(r.servingReader);
  const toModel = kit.track(r.toModel);
  let reduced = host.reduced();
  let feed: boolean = SKEW.start;
  /** Events sent, events in the log, events each reader has read. */
  let sent = 0;
  let written = 0;
  let readT = 0;
  let readS = 0;
  let busyT = 0;
  let busyS = 0;
  let clock = 0;
  let look = LOOK;
  const differ = new Array<boolean>(SKEW.features).fill(false);
  const hitT = new Array<number>(SKEW.features).fill(0);
  const hitS = new Array<number>(SKEW.features).fill(0);
  /** Pointer x offsets (world units from cell 0). */
  const at = { t: 0, s: 0 };
  const runs = new Runs();

  const still = () => {
    runs.clear();
    hitT.fill(0);
    hitS.fill(0);
    // A full log that both readers have read; or two paths after an outage.
    sent = written = readT = readS = SKEW.cells;
    busyT = busyS = 0;
    for (let f = 0; f < SKEW.features; f++) differ[f] = !feed && differs(f);
    const end = feed ? pointerX(SKEW.cells - 1) - pointerX(0) : 0;
    at.t = at.s = end;
  };
  const toggle = () => {
    feed = !feed;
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
  still();

  const send = () => {
    const n = sent++;
    const f = featureOf(n);
    if (feed) {
      runs.add({
        track: toFeed,
        s: 0,
        back: false,
        speed: SPEED,
        done: () => {
          written = Math.max(written, n + 1);
        },
      });
      return;
    }
    runs.add({
      track: toTraining,
      s: 0,
      back: false,
      speed: SPEED,
      done: () => {
        hitT[f] = HIT;
      },
    });
    const lost = inOutage(n);
    runs.add({
      track: toServing,
      s: 0,
      back: false,
      speed: SPEED,
      ...(lost ? { tone: "fail" } : {}),
      done: () => {
        differ[f] = lost;
        if (!lost) hitS[f] = HIT;
      },
    });
  };
  const readers = (dt: number) => {
    busyT -= dt;
    busyS -= dt;
    if (busyT <= 0 && readT < written) {
      const f = featureOf(readT++);
      busyT = READ;
      runs.add({
        track: trainingReader,
        s: 0,
        back: false,
        speed: SPEED,
        done: () => {
          hitT[f] = HIT;
        },
      });
    }
    // The serving reader waits in the outage at its saved position, then replays.
    const down = inOutage(Math.max(0, sent - 1));
    if (!down && busyS <= 0 && readS < written) {
      const f = featureOf(readS++);
      busyS = written - readS > 1 ? REPLAY : READ;
      runs.add({
        track: servingReader,
        s: 0,
        back: false,
        speed: SPEED,
        done: () => {
          hitS[f] = HIT;
        },
      });
    }
  };
  const place = (part: SVGGElement | null, key: "t" | "s", read: number, dt: number) => {
    const target = pointerX((read + SKEW.cells - 1) % SKEW.cells) - pointerX(0);
    // A wrap to the start of the log jumps; other steps glide.
    at[key] = target < at[key] || reduced ? target : follow(at[key], target, dt, 0.08);
    attr(part, "transform", at[key] ? offset(host.cam, [at[key], 0, 0]) : null);
  };

  return {
    tick(dt) {
      const model = skew(feed);
      host.say(
        fill(kit.template, {
          mode: kit.word(model.mode),
          differ: num(model.differ, host.locale),
          total: num(model.features, host.locale),
        }),
      );
      attr(host.stage, "aria-checked", String(feed));
      const pool = kit.pool(reduced, 32);
      if (pool) {
        for (let f = 0; f < SKEW.features; f++) {
          hitT[f] = Math.max(0, (hitT[f] as number) - dt);
          hitS[f] = Math.max(0, (hitS[f] as number) - dt);
        }
        clock -= dt;
        while (clock <= 0) {
          clock += EVERY;
          send();
        }
        if (feed) readers(dt);
        look -= dt;
        if (look <= 0) {
          look += LOOK;
          runs.add({ track: toModel, s: 0, back: false, speed: SPEED });
        }
        runs.step(dt);
      }
      if (feed) {
        place(pointers.t, "t", readT, dt);
        place(pointers.s, "s", readS, dt);
      } else {
        attr(pointers.t, "transform", null);
        attr(pointers.s, "transform", null);
      }
      // Log cells: written ones are copper; the serving reader's backlog is gold.
      cells.forEach((cell, k) => {
        const filled = feed && (written >= SKEW.cells || k < written);
        const behind = (written - 1 - k + SKEW.cells) % SKEW.cells;
        flag(cell, filled);
        attr(cell, "data-wait", feed && behind < written - readS ? "" : null);
      });
      train.forEach((cell, f) => {
        attr(cell, "data-hit", (hitT[f] as number) > 0 ? "" : null);
      });
      serve.forEach((cell, f) => {
        attr(cell, "data-hit", (hitS[f] as number) > 0 ? "" : null);
        attr(cell, "data-hot", differ[f] ? "" : null);
      });
      if (!pool) return false;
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
