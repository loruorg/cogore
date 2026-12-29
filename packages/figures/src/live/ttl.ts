import { TOP } from "../figures/layouts";
import { fill, num, span } from "../models/format";
import { TTL_LAYOUT as L, startAge, TTL, ttl } from "../models/ttl";
import { attr, type Controller, flag, type Host, seeded, slider, stageKit } from "./core";

const SPEED = 90;
const ASK = 0.5;

interface Trip {
  leg: "ask" | "answer" | "fetch" | "back";
  s: number;
  entry: number;
}

/**
 * Freshness: each cached answer ages toward its TTL, then the resolver asks the origin again
 * and the age bar empties. Now and then the origin's address changes; until an entry expires
 * it keeps the old address (a hot cell), and the clients it answers get old data.
 */
export default function ttlLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ageCells = Array.from({ length: TTL.entries }, (_, k) =>
    Array.from({ length: TTL.cells }, (_, c) =>
      host.find<SVGPathElement>(`[data-age="${k}-${c}"]`),
    ),
  );
  const entries = Array.from({ length: TTL.entries }, (_, k) =>
    host.find<SVGPathElement>(`[data-entry="${k}"]`),
  );
  const lamp =
    host.find<SVGGElement>('[data-k="origin"]')?.querySelector<SVGPathElement>("[data-lamp]") ??
    null;
  const { resolver: r, origin } = L;
  const lane = (x0: number, x1: number, y: number) =>
    kit.track([
      [x0, y],
      [x1, y],
    ]);
  const tracks = {
    ask: lane(33.2, r.x - 1, L.ask),
    answer: lane(r.x - 1, 33.2, L.answer),
    fetch: lane(r.x + r.w + 3.2, origin.x - 1, L.ask),
    back: lane(origin.x - 1, r.x + r.w + 3.2, L.answer),
  };
  const random = seeded(23);
  let reduced = host.reduced();
  let index: number = TTL.start;
  const ages = Array.from({ length: TTL.entries }, (_, k) => startAge(k));
  const held = new Array<number>(TTL.entries).fill(0);
  const fetching = new Array<boolean>(TTL.entries).fill(false);
  let version = 0;
  let change = TTL.change;
  let next = 0;
  let trips: Trip[] = [];

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: TTL.ttls.length - 1,
    step: 1,
    value: index,
    text: (value) => span(ttl(value).seconds, host.locale),
    change: (value) => {
      index = value;
    },
  });

  return {
    tick(dt) {
      const model = ttl(index);
      host.say(
        fill(kit.template, {
          ttl: span(model.seconds, host.locale),
          lookups: num(model.lookupsPerHour, host.locale),
        }),
      );
      ageCells.forEach((cells, k) => {
        const lit = Math.round((ages[k] as number) * TTL.cells);
        cells.forEach((cell, c) => {
          flag(cell, c < lit);
        });
        attr(entries[k], "data-stale", held[k] === version ? null : "");
      });
      attr(lamp, "data-state", version % 2 ? "idle" : null);
      const pool = kit.pool(reduced, 32);
      if (!pool) return false;
      change -= dt;
      if (change <= 0) {
        change += TTL.change;
        version += 1;
      }
      for (let k = 0; k < TTL.entries; k++) {
        if (fetching[k]) continue;
        ages[k] = Math.min(1, (ages[k] as number) + dt / model.screen);
        if ((ages[k] as number) >= 1) {
          fetching[k] = true;
          trips.push({ leg: "fetch", s: 0, entry: k });
        }
      }
      next -= dt;
      while (next <= 0) {
        next += ASK;
        trips.push({ leg: "ask", s: 0, entry: Math.floor(random() * TTL.entries) });
      }
      trips = trips.filter((trip) => {
        const track = tracks[trip.leg];
        trip.s += (SPEED * dt) / Math.max(1, track.length);
        if (trip.s < 1) return true;
        if (trip.leg === "ask") {
          trip.leg = "answer";
          trip.s = 0;
          return true;
        }
        if (trip.leg === "fetch") {
          trip.leg = "back";
          trip.s = 0;
          return true;
        }
        if (trip.leg === "back") {
          ages[trip.entry] = 0;
          held[trip.entry] = version;
          fetching[trip.entry] = false;
        }
        return false;
      });
      pool.begin();
      for (const trip of trips) {
        const [x, y, a] = tracks[trip.leg].at(trip.s);
        const back = trip.leg === "answer" || trip.leg === "back";
        const stale = trip.leg === "answer" && held[trip.entry] !== version;
        pool.draw(x, y, a, back, stale ? "slow" : "");
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) trips = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
