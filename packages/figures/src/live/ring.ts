import { TOP } from "../figures/layouts";
import { project } from "../iso";
import { fill, num } from "../models/format";
import {
  arcOf,
  keyAt,
  moved,
  NODE_AT,
  nodeCenter,
  owner,
  RING,
  type RingMode,
  ringPath,
} from "../models/ring";
import { pathOf } from "../svg";
import {
  attr,
  type Controller,
  control,
  flag,
  type Host,
  landing,
  seeded,
  stageKit,
  Track,
} from "./core";

const SPEED = 90;
const LAND = 0.4;

interface Trip {
  track: Track;
  s: number;
  tone: string;
}

/**
 * The hash ring: arrow keys add or remove a node, a tap switches between the ring and a
 * modulo hash. Lit pads are the keys that changed owner in the last change; marks carry
 * them to their new node. Requests walk forward on the ring to the node that owns them.
 */
export default function ringLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const { cam } = host;
  const keys = host.all<SVGPathElement>("[data-key]");
  const nodes = NODE_AT.map((_, n) => host.find<SVGGElement>(`[data-k="node-${n}"]`));
  const stubs = NODE_AT.map((_, n) => host.find<SVGPathElement>(`[data-stub="${n}"]`));
  const arc = host.find<SVGPathElement>('[data-k="arc"]');
  const z = TOP + 0.3;
  const floor = (points: [number, number][]) => points.map(([x, y]) => [x, y, z] as const);
  /** From key i forward on the ring to node n, then out to the node. */
  const route = (i: number, n: number) => {
    const at = NODE_AT[n] ?? 0;
    const [cx, cy] = nodeCenter(n);
    return new Track(cam, [...floor(ringPath(keyAt(i), at)), [cx, cy, z]]);
  };
  const random = seeded(5);
  let reduced = host.reduced();
  let count: number = RING.start;
  let mode: RingMode = "ring";
  const placed: number[] = NODE_AT.map((_, n) => (n < count ? 1 : 0));
  let trips: Trip[] = [];
  let next = 0.4;
  let lit = new Set(moved(count, mode));
  const arcPath = () => {
    const [a0, a1] = arcOf(count);
    return pathOf(ringPath(a0, a1).map(([x, y]) => project(cam, [x, y, TOP])));
  };
  let arcD = arcPath();

  const change = (nextCount: number, nextMode: RingMode) => {
    const from = count;
    const fromMode = mode;
    count = nextCount;
    mode = nextMode;
    // Lit keys: the ones that change owner between count - 1 and count nodes.
    lit = new Set(moved(count, mode));
    arcD = arcPath();
    if (reduced) return;
    // The keys that move now travel from their old node to their new one.
    for (let i = 0; i < RING.keys; i++) {
      const a = owner(i, from, fromMode);
      const b = owner(i, count, mode);
      if (a !== b && trips.length < 24)
        trips.push({ track: route(i, b), s: -random() * 0.4, tone: "slow" });
    }
  };
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        change(count, mode === "ring" ? "modulo" : "ring");
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : event.key === "Home"
              ? RING.min - count
              : event.key === "End"
                ? RING.max - count
                : 0;
      if (!delta) return false;
      const target = Math.min(RING.max, Math.max(RING.min, count + delta));
      if (target !== count) change(target, mode);
      return true;
    },
    () => change(count, mode === "ring" ? "modulo" : "ring"),
  );

  return {
    tick(dt) {
      let settling = false;
      nodes.forEach((part, n) => {
        const target = n < count ? 1 : 0;
        const value = reduced
          ? target
          : Math.min(
              1,
              Math.max(
                0,
                (placed[n] as number) + Math.sign(target - (placed[n] as number)) * (dt / LAND),
              ),
            );
        placed[n] = value;
        if (value !== target) settling = true;
        if (part) landing(cam, part, value);
        attr(stubs[n], "style", value > 0 ? null : "display:none");
      });
      keys.forEach((pad, i) => {
        flag(pad, lit.has(i));
      });
      attr(arc, "d", arcD);
      flag(arc, mode === "ring");
      host.say(
        fill(kit.template, {
          mode: kit.word(mode),
          from: num(count - 1, host.locale),
          to: num(count, host.locale),
          moved: num(lit.size, host.locale),
          keys: num(RING.keys, host.locale),
        }),
      );
      attr(host.stage, "aria-description", `${kit.word(mode)}, ${num(count, host.locale)}`);
      const pool = kit.pool(reduced, 32);
      if (!pool) return settling;
      // A request every 0.6 s from a random key to the node that owns it.
      next -= dt;
      if (next <= 0) {
        next += 0.6;
        const i = Math.floor(random() * RING.keys);
        trips.push({ track: route(i, owner(i, count, mode)), s: 0, tone: "" });
      }
      trips = trips.filter((trip) => {
        trip.s += (SPEED * dt) / Math.max(1, trip.track.length);
        return trip.s < 1;
      });
      pool.begin();
      for (const trip of trips) {
        if (trip.s < 0) continue;
        const [x, y, a] = trip.track.at(trip.s);
        pool.draw(x, y, a, false, trip.tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) trips = [];
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-description");
      kit.restore();
    },
  };
}
