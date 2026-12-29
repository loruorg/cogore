import { TOP } from "../figures/layouts";
import { type FailedShape, type FailedState, FAILED as L } from "../models/failed";
import { attr, type Controller, clamp, type Host, stageKit, Track } from "./core";

const SPEED = 70;
/** Seconds the crack takes to draw. */
const CRACK = 0.16;
/** Distance between two waiting marks, world units. */
const GAP = 4.4;
/** Seconds between two arrivals at a part (a link gets one per lane twice as often). */
const ARRIVE = 0.18;

interface Mark {
  s: number;
  lane: number;
  held: boolean;
}

interface Lane {
  track: Track;
  /** GAP as a fraction of the lane. */
  unit: number;
}

/**
 * The failed part, after the report is readable: requests keep coming. An overloaded part
 * takes them slower than they come, so they stack at its input and the extra ones never get
 * in; a full link packs its lanes; a cracked part, a full store and a cut link turn them to
 * the fail tone where they stop.
 */
export default function failedLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const layer = kit.layer;
  const shape = (layer?.dataset.shape ?? "server") as FailedShape;
  const state = (layer?.dataset.state ?? "overload") as FailedState;
  const load = Math.max(1, Number(layer?.dataset.load) || 1);
  const crack = host.find<SVGPathElement>('[data-k="crack"]');
  const link = shape === "link";
  const z = link ? TOP + L.pipe.z + L.pipe.h + 0.3 : TOP + 0.3;
  const lane = (x0: number, x1: number, y: number): Lane => ({
    track: new Track(host.cam, [
      [x0, y, z],
      [x1, y, z],
    ]),
    unit: GAP / (x1 - x0),
  });
  const lanes = link
    ? [
        lane(L.pipe.x0 + 1, L.pipe.x1 - 1, L.pipe.y - 2),
        lane(L.pipe.x0 + 1, L.pipe.x1 - 1, L.pipe.y + 2),
      ]
    : [lane(33.2, 62.8, 35)];
  /** Where a mark stops: the part's input, the gap of a cut link, or the end (it leaves). */
  const stop =
    state === "cut" ? 0.46 : state === "overload" && !link ? 1 - (lanes[0]?.unit ?? 0) * 0.5 : 1;
  let reduced = host.reduced();
  let crackAt = reduced ? 1 : 0;
  let marks: Mark[] = [];
  let next = 0;
  let drain = 0;
  let turn = 0;
  if (!reduced) attr(crack, "stroke-dasharray", "0 1");

  return {
    tick(dt) {
      if (crack && crackAt < 1) {
        crackAt = reduced ? 1 : clamp(crackAt + dt / CRACK);
        attr(crack, "stroke-dasharray", crackAt >= 1 ? null : `${crackAt.toFixed(3)} 1`);
      }
      const pool = kit.pool(reduced, 48);
      if (!pool) return false;
      next -= dt;
      while (next <= 0) {
        next += link && state === "overload" ? ARRIVE / 4 : ARRIVE;
        marks.push({ s: 0, lane: turn++ % lanes.length, held: false });
      }
      // An overloaded part takes one waiting request per ARRIVE x load seconds.
      let take = false;
      if (state === "overload" && !link) {
        drain -= dt;
        if (drain <= 0) {
          drain += ARRIVE * load;
          take = true;
        }
      }
      marks.sort((a, b) => b.s - a.s);
      const ahead = lanes.map(() => Number.POSITIVE_INFINITY);
      const keep: Mark[] = [];
      for (const mark of marks) {
        const { track, unit } = lanes[mark.lane] as Lane;
        if (take && mark.s >= stop - 1e-3) {
          take = false;
          continue;
        }
        const limit = Math.min(stop, (ahead[mark.lane] as number) - unit);
        const moved = Math.min(limit, mark.s + (SPEED * dt) / Math.max(1, track.length));
        mark.held = moved < mark.s + 1e-6 && mark.s > 0;
        mark.s = Math.max(mark.s, moved);
        // No room at the back of the stack: the request never gets in.
        if (limit <= 0) continue;
        ahead[mark.lane] = mark.s;
        if (mark.s >= 1) continue;
        keep.push(mark);
      }
      marks = keep.slice(0, 48);
      pool.begin();
      for (const mark of marks) {
        const { track } = lanes[mark.lane] as Lane;
        const [x, y, a] = track.at(mark.s);
        const end = state === "cut" ? mark.s > stop - 0.12 : mark.s > 0.78;
        const tone =
          state === "overload"
            ? mark.held || (link && mark.s < 0.1)
              ? "slow"
              : ""
            : end
              ? "fail"
              : "";
        pool.draw(x, y, a, false, tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        marks = [];
        crackAt = 1;
        attr(crack, "stroke-dasharray", null);
      }
    },
    destroy() {
      attr(crack, "stroke-dasharray", null);
      kit.restore();
    },
  };
}
