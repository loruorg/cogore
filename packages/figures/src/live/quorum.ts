import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import { asked, overlap, QUORUM, quorumRoute, written } from "../models/quorum";
import { attr, type Controller, control, flag, type Host, stageKit, type Track } from "./core";

const SPEED = 80;
const HOLD = 1.6;

interface Trip {
  replica: number;
  s: number;
  back: boolean;
  read: boolean;
}

/**
 * Quorums: a write goes out to W replicas, then a read asks R replicas. A read that meets a
 * replica with the newest write returns it; one that meets none returns old data (hot tone).
 * Left and right arrows change R; up and down, or a tap, change W.
 */
export default function quorumLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const versions = Array.from({ length: QUORUM.n }, (_, i) =>
    host.find<SVGPathElement>(`[data-ver="${i}"]`),
  );
  const lamps = Array.from({ length: QUORUM.n }, (_, i) =>
    host.find<SVGPathElement>(`[data-read="${i}"]`),
  );
  const verdict = host.find<SVGPathElement>('[data-k="verdict"]');
  const both = Array.from({ length: QUORUM.n }, (_, i) =>
    host.find<SVGPathElement>(`[data-both="${i}"]`),
  );
  const routes: Track[] = Array.from({ length: QUORUM.n }, (_, i) => kit.track(quorumRoute(i)));
  let reduced = host.reduced();
  let w: number = QUORUM.w;
  let r: number = QUORUM.r;
  let phase: "write" | "read" | "hold" = "hold";
  let wait = HOLD;
  let trips: Trip[] = [];
  const has = new Array<boolean>(QUORUM.n).fill(false);
  const read = new Array<boolean>(QUORUM.n).fill(false);
  let result: "fresh" | "stale" | null = null;

  /** The end state of one round, as the static frame shows it. */
  const settle = () => {
    const ws = new Set(written(w));
    const rs = new Set(asked(r));
    for (let i = 0; i < QUORUM.n; i++) {
      has[i] = ws.has(i);
      read[i] = rs.has(i);
    }
    result = overlap(w, r) > 0 ? "fresh" : "stale";
  };
  const restart = () => {
    if (reduced) {
      settle();
      return;
    }
    has.fill(false);
    read.fill(false);
    result = null;
    phase = "write";
    trips = written(w).map((replica) => ({ replica, s: 0, back: false, read: false }));
  };
  settle();
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      const keys: Record<string, [number, number]> = {
        ArrowLeft: [0, -1],
        ArrowRight: [0, 1],
        ArrowDown: [-1, 0],
        ArrowUp: [1, 0],
        " ": [1, 0],
        Enter: [1, 0],
      };
      const step = keys[event.key];
      if (!step) return false;
      const wrap = event.key === " " || event.key === "Enter";
      w = wrap ? (w % QUORUM.n) + 1 : Math.min(QUORUM.n, Math.max(1, w + step[0]));
      r = Math.min(QUORUM.n, Math.max(1, r + step[1]));
      restart();
      return true;
    },
    () => {
      w = (w % QUORUM.n) + 1;
      restart();
    },
  );

  return {
    tick(dt) {
      versions.forEach((cell, i) => {
        flag(cell, Boolean(has[i]));
      });
      lamps.forEach((lamp, i) => {
        attr(lamp, "data-state", read[i] ? null : "idle");
        flag(both[i], Boolean(read[i] && has[i]));
      });
      attr(verdict, "data-state", result === "stale" ? "hot" : result === "fresh" ? null : "idle");
      const fresh = overlap(w, r) > 0;
      host.say(
        fill(kit.template, {
          w: num(w, host.locale),
          r: num(r, host.locale),
          n: num(QUORUM.n, host.locale),
          verdict: kit.word(fresh ? "fresh" : "stale"),
        }),
      );
      attr(host.stage, "aria-description", `W ${w}, R ${r}`);
      const pool = kit.pool(reduced, 16);
      if (!pool) return false;
      if (phase === "hold") {
        wait -= dt;
        if (wait <= 0) restart();
      }
      const keep: Trip[] = [];
      for (const trip of trips) {
        const track = routes[trip.replica] as Track;
        trip.s += (SPEED * dt) / Math.max(1, track.length);
        if (trip.s < 1) {
          keep.push(trip);
          continue;
        }
        if (!trip.back) {
          // At the replica: a write stores the newest version; a read looks at it.
          if (trip.read) read[trip.replica] = true;
          else has[trip.replica] = true;
          keep.push({ ...trip, s: 0, back: true });
        }
      }
      trips = keep;
      if (phase === "write" && !trips.length) {
        phase = "read";
        trips = asked(r).map((replica) => ({ replica, s: 0, back: false, read: true }));
      } else if (phase === "read" && !trips.length) {
        phase = "hold";
        wait = HOLD;
        result = asked(r).some((i) => has[i]) ? "fresh" : "stale";
      }
      pool.begin();
      for (const trip of trips) {
        const track = routes[trip.replica] as Track;
        const [x, y, a] = track.at(trip.back ? 1 - trip.s : trip.s);
        // A read answer is hot when that replica has old data.
        const tone = trip.read && trip.back && !has[trip.replica] ? "slow" : "";
        pool.draw(x, y, trip.back ? a + 180 : a, trip.back, tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        trips = [];
        settle();
      } else restart();
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-description");
      kit.restore();
    },
  };
}
