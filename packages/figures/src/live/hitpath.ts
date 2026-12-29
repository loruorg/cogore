import { TOP } from "../figures/layouts";
import { fill } from "../models/format";
import {
  CELLS,
  cellTone,
  HITPATH_DEFAULT,
  HITPATH_SETS,
  type HitSet,
  hitLanes,
  hitValues,
} from "../models/hitpath";
import { readSet } from "../models/sets";
import {
  attr,
  type Controller,
  control,
  follow,
  type Host,
  heat,
  landing,
  seeded,
  stageKit,
  type Track,
} from "./core";
import { modeKeys } from "./kit4";

const SPEED = 80;
const EVERY = 0.3;
const LAND = 0.4;
/** Seconds between two flips when the cells change after a mode switch. */
const FLIP = 0.04;
/** Seconds between two expiries of the hot key, and the readers that miss at one. */
const EXPIRY = 3.4;
const READERS = 6;

type Leg = "toCache" | "toSource" | "fromSource" | "fromCache";

interface Mark {
  leg: Leg;
  s: number;
  hit: boolean;
  /** The one read that fills the cache for the waiting readers. */
  fill?: boolean;
  tone: string;
}

/**
 * Requests run from the client to the cache. A hit turns back at the cache; a miss runs on
 * to the source and back. A tap switches the set between its naive mode and its fix: the
 * key cells change one by one, the cache lands or lifts, and the source heats or cools.
 * For a hot key that expires, all readers miss at once, or one read fills and the rest wait.
 */
export default function hitpathLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ref = readSet(host.svg, HITPATH_SETS, HITPATH_DEFAULT);
  const set = HITPATH_SETS[ref.id] as HitSet;
  const cells = Array.from({ length: CELLS }, (_, i) =>
    host.find<SVGPathElement>(`[data-kc="${i}"]`),
  );
  const cachePart = host.find<SVGGElement>('[data-k="cache"]');
  const sourcePart = host.find<SVGGElement>('[data-k="source"]');
  const lanes = hitLanes();
  const tracks: Record<Leg, Track> = {
    toCache: kit.track(lanes.toCache),
    toSource: kit.track(lanes.toSource),
    fromSource: kit.track(lanes.fromSource),
    fromCache: kit.track(lanes.fromCache),
  };
  const random = seeded(11);
  let reduced = host.reduced();
  let mode = ref.mode;
  let placed = set.modes[mode]?.cache ? 1 : 0;
  let warm = set.modes[mode]?.load ?? 0;
  let spike = 0;
  /** Seconds until each cell shows the tone of the current mode. */
  const flips = cells.map(() => 0);
  let marks: Mark[] = [];
  let next = 0;
  let expiry = EXPIRY;
  /** Readers of the expired key still to come, and the readers that wait for the fill. */
  let readers = 0;
  let filling = false;
  let held = 0;

  const switchTo = (value: number) => {
    if (value === mode) return;
    mode = value;
    cells.forEach((_, i) => {
      flips[i] = reduced ? 0 : ((i * 7) % CELLS) * FLIP;
    });
    readers = 0;
    filling = false;
    held = 0;
    marks = marks.filter((mark) => !mark.fill);
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      const value = modeKeys(event.key, mode, set.modes.length);
      if (value === null) return false;
      switchTo(value);
      return true;
    },
    () => switchTo((mode + 1) % set.modes.length),
  );

  const step = (dt: number) => {
    const now = set.modes[mode];
    if (!now) return;
    next -= dt;
    if (next <= 0) {
      next += EVERY * (0.7 + random() * 0.6);
      if (readers > 0) {
        readers -= 1;
        if (now.expiry === "one" && filling) held += 1;
        else {
          marks.push({
            leg: "toCache",
            s: 0,
            hit: false,
            fill: now.expiry === "one",
            tone: "slow",
          });
          if (now.expiry === "one") filling = true;
        }
      } else {
        const hit = placed >= 1 && now.cache && random() < now.hit;
        marks.push({ leg: "toCache", s: 0, hit, tone: "" });
      }
    }
    if (now.expiry) {
      expiry -= dt;
      if (expiry <= 0) {
        expiry = EXPIRY;
        readers = READERS;
      }
    }
    marks = marks.filter((mark) => {
      mark.s += (SPEED * dt) / Math.max(1, tracks[mark.leg].length);
      if (mark.s < 1) return true;
      mark.s = 0;
      if (mark.leg === "toCache") mark.leg = mark.hit ? "fromCache" : "toSource";
      else if (mark.leg === "toSource") {
        mark.leg = "fromSource";
        if (now.expiry === "storm" && mark.tone === "slow") spike = Math.min(1, spike + 0.25);
      } else if (mark.leg === "fromSource") {
        mark.leg = "fromCache";
        if (mark.fill) {
          // The fill is back: every waiting reader gets the same answer.
          for (let k = 0; k < held; k++)
            marks.push({ leg: "fromCache", s: -k * 0.06, hit: true, tone: "" });
          held = 0;
          filling = false;
          mark.fill = false;
        }
      } else return false;
      return true;
    });
  };

  return {
    tick(dt) {
      const now = set.modes[mode] ?? set.modes[1];
      let settling = false;
      cells.forEach((cell, i) => {
        const wait = (flips[i] ?? 0) - dt;
        flips[i] = Math.max(0, wait);
        if (wait > 0) {
          settling = true;
          return;
        }
        const tone = cellTone(now, i);
        attr(cell, "data-on", tone === "on" ? "" : null);
        attr(cell, "data-dup", tone === "dup" ? "" : null);
        attr(cell, "data-neg", tone === "neg" ? "" : null);
      });
      const target = now.cache ? 1 : 0;
      placed = reduced
        ? target
        : Math.min(1, Math.max(0, placed + Math.sign(target - placed) * (dt / LAND)));
      if (placed !== target) settling = true;
      if (cachePart) landing(host.cam, cachePart, placed);
      spike = reduced ? 0 : Math.max(0, spike - dt * 0.5);
      const load = Math.min(1, now.load + spike);
      warm = reduced ? load : follow(warm, load, dt, 0.5);
      if (warm !== load) settling = true;
      heat(sourcePart, warm);
      attr(host.stage, "aria-checked", String(mode === set.modes.length - 1));
      host.say(fill(kit.template, hitValues(ref.id, mode, host.locale, kit.word)));
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      step(dt);
      pool.begin();
      for (const mark of marks) {
        if (mark.s < 0) continue;
        const back = mark.leg === "fromSource" || mark.leg === "fromCache";
        const [x, y, a] = tracks[mark.leg].at(mark.s);
        pool.draw(x, y, a, back, mark.tone);
      }
      // Readers that wait for the fill stack at the cache input.
      for (let k = 0; k < held; k++) {
        const [x, y, a] = tracks.toCache.at(1 - (k * 4 + 2) / Math.max(1, tracks.toCache.length));
        pool.draw(x, y, a, false, "slow");
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        marks = [];
        readers = 0;
        held = 0;
        filling = false;
        flips.fill(0);
      }
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-checked");
      kit.restore();
    },
  };
}
