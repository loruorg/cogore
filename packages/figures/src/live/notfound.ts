import { TOP } from "../figures/layouts";
import { NOTFOUND_LAYOUT as L, notfoundRoute } from "../models/notfound";
import { type Controller, type Host, seeded, stageKit } from "./core";

const SPEED = 60;
const EVERY = 0.5;
/** Seconds a request stays at the broken edge in the fail tone. */
const STOP = 0.6;

interface Mark {
  lane: number;
  /** -1 on the way in from the connector. */
  s: number;
  stop: number;
}

/**
 * Requests come in and run to the broken edge, where the copper ends; each one stops there in
 * the fail tone. Nothing to control: the page links lead back to the game.
 */
export default function notfoundLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const lanes = L.lanes.map((_, i) => kit.track(notfoundRoute(i)));
  const inbound = kit.track([
    [L.entry.x + L.entry.w + 3.2, L.lanes[1]],
    [L.router.x - 3.2, L.lanes[1]],
  ]);
  const random = seeded(4);
  let reduced = host.reduced();
  let marks: Mark[] = [];
  let next = 0;
  return {
    tick(dt) {
      const pool = kit.pool(reduced, 24);
      if (!pool) return false;
      next -= dt;
      if (next <= 0) {
        next += EVERY * (0.7 + random() * 0.6);
        marks.push({ lane: Math.floor(random() * lanes.length), s: -1, stop: 0 });
      }
      marks = marks.filter((mark) => {
        if (mark.stop > 0) {
          mark.stop -= dt;
          return mark.stop > 0;
        }
        const track = mark.s < 0 ? inbound : (lanes[mark.lane] ?? inbound);
        const step = (SPEED * dt) / Math.max(1, track.length);
        if (mark.s < 0) {
          mark.s = Math.min(0, mark.s + step);
          if (mark.s >= 0) mark.s = 0.0001;
          return true;
        }
        mark.s = Math.min(1, mark.s + step);
        if (mark.s >= 1) mark.stop = STOP;
        return true;
      });
      pool.begin();
      for (const mark of marks) {
        const [x, y, a] =
          mark.s < 0 ? inbound.at(1 + mark.s) : (lanes[mark.lane] ?? inbound).at(mark.s);
        pool.draw(x, y, a, false, mark.stop > 0 ? "fail" : "");
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) marks = [];
    },
    destroy() {
      kit.restore();
    },
  };
}
