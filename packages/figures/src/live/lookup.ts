import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import { INDEX, index, indexLanes, treePath } from "../models/lookup";
import {
  attr,
  type Controller,
  control,
  follow,
  type Host,
  heat,
  landing,
  Runs,
  seeded,
  stageKit,
} from "./core";

const SPEED = 90;
/** Screen seconds between lookups, per tree step, and for a full scan of the 64 cells. */
const EVERY = 1;
const STEP = 0.14;
const SWEEP = 1.8;
const LAND = 0.45;

/**
 * With the index, each query walks the tree: the root, one inner page, one leaf, then one
 * row. Without it, the index lifts away and each query reads every row: a sweep across the
 * whole table, and the API runs hot. A tap adds or removes the index.
 */
export default function indexLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const cells = Array.from({ length: INDEX.grid * INDEX.grid }, (_, i) =>
    host.find<SVGPathElement>(`[data-rw="${i}"]`),
  );
  const root = host.find<SVGPathElement>('[data-nd="root"]');
  const inner = [0, 1, 2].map((k) => host.find<SVGPathElement>(`[data-nd="i${k}"]`));
  const leaves = Array.from({ length: 9 }, (_, k) =>
    host.find<SVGPathElement>(`[data-nd="l${k}"]`),
  );
  const part = host.find<SVGGElement>('[data-k="index"]');
  const api = host.find<SVGGElement>('[data-k="api"]');
  const lanes = indexLanes();
  const track = {
    scan: kit.track(lanes.scan),
    look: kit.track(lanes.look),
    fetch: kit.track(lanes.fetch),
  };
  const random = seeded(29);
  let reduced = host.reduced();
  let on: boolean = INDEX.start;
  let placed = on ? 1 : 0;
  let warm = on ? 0.12 : 0.88;
  let target: number = INDEX.target;
  /** Tree step of the lookup that runs: -1 none, 0 root, 1 inner, 2 leaf, 3 row found. */
  let step = 3;
  let stepClock = 0;
  let next = EVERY;
  let sweep = 1;
  let scanNext = 0;
  const runs = new Runs();

  const flip = () => {
    on = !on;
    runs.clear();
    step = on ? 3 : -1;
    sweep = on ? 1 : 0;
    next = 0.3;
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      flip();
      return true;
    },
    flip,
  );

  return {
    tick(dt) {
      attr(host.stage, "aria-checked", String(on));
      const model = index(on);
      host.say(
        fill(kit.template, {
          mode: kit.word(on ? "on" : "off"),
          reads: fill(kit.word(on ? "pages" : "rows"), { n: num(model.reads, host.locale) }),
          writes: num(model.writes, host.locale),
        }),
      );
      if (reduced) {
        placed = on ? 1 : 0;
        warm = on ? 0.12 : 0.88;
        target = INDEX.target;
        step = 3;
        sweep = 1;
      }
      if (part) landing(host.cam, part, placed);
      heat(api, warm);
      const { leaf, inner: path } = treePath(target);
      attr(root, "data-on", on && step >= 0 ? "" : null);
      inner.forEach((cell, k) => {
        attr(cell, "data-on", on && step >= 1 && k === path ? "" : null);
      });
      leaves.forEach((cell, k) => {
        attr(cell, "data-on", on && step >= 2 && k === leaf ? "" : null);
      });
      const swept = Math.floor(sweep * cells.length);
      cells.forEach((cell, i) => {
        attr(cell, "data-on", !on && i < swept ? "" : null);
        attr(cell, "data-hit", (on ? step >= 3 : sweep >= 1) && i === target ? "" : null);
      });
      const pool = kit.pool(reduced, 32);
      if (!pool) return false;
      const goal = on ? 1 : 0;
      placed = Math.min(1, Math.max(0, placed + Math.sign(goal - placed) * (dt / LAND)));
      warm = follow(warm, on ? 0.12 : 0.88, dt, 0.4);
      if (on) {
        next -= dt;
        if (next <= 0 && placed >= 1) {
          next = EVERY;
          step = -1;
          runs.add({
            track: track.look,
            s: 0,
            back: false,
            speed: SPEED,
            done: () => {
              target = Math.floor(random() * cells.length);
              step = 0;
              stepClock = 0;
            },
          });
        }
        if (step >= 0 && step < 2) {
          stepClock += dt;
          if (stepClock >= STEP) {
            stepClock = 0;
            step += 1;
            if (step === 2)
              runs.add({
                track: track.fetch,
                s: 0,
                back: false,
                speed: SPEED,
                done: () => {
                  step = 3;
                },
              });
          }
        }
      } else {
        // A full scan: every row, every query.
        sweep += dt / SWEEP;
        if (sweep >= 1.25) {
          sweep = 0;
          target = Math.floor(random() * cells.length);
        }
        scanNext -= dt;
        if (scanNext <= 0) {
          scanNext = 0.12;
          runs.add({ track: track.scan, s: 0, back: false, speed: SPEED * 1.4 });
        }
      }
      runs.step(dt);
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) runs.clear();
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
