import { TOP } from "../figures/layouts";
import { DEDUPE, dedupe, isCopy, DEDUPE_LAYOUT as L, losesAck } from "../models/dedupe";
import { fill, num } from "../models/format";
import { attr, type Controller, control, flag, type Host, stageKit, type Track } from "./core";

const SPEED = 90;
const EVERY = 0.6;
const HOLD = 2;

interface Trip {
  i: number;
  leg: "deliver" | "check" | "apply" | "reject" | "ack";
  s: number;
}

/**
 * At-least-once delivery: the queue sends each payment message; a lost ack makes it send the
 * same message again. With the ID check on, the second copy turns back at the store; with it
 * off, the ledger charges it twice (a hot cell). A tap turns the check on or off.
 */
export default function dedupeLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ids = host.all<SVGPathElement>("[data-id]");
  const pays = host.all<SVGPathElement>("[data-pay]");
  const store = host.find<SVGGElement>('[data-k="store"]');
  const { queue, consumer, store: s, ledger } = L;
  const lane = (x0: number, x1: number, y: number) =>
    kit.track([
      [x0, y],
      [x1, y],
    ]);
  const deliver = lane(queue.x + queue.w + 3.2, consumer.x - 1, L.go);
  const ack = lane(consumer.x - 1, queue.x + queue.w + 3.2, L.back);
  const check = lane(consumer.x + consumer.w + 3.2, s.x - 1, L.go);
  const reject = lane(s.x - 1, consumer.x + consumer.w + 3.2, L.back);
  const apply = lane(s.x + s.w + 3.2, ledger.x - 1, L.go);
  const tracks: Record<Trip["leg"], Track> = { deliver, check, apply, reject, ack };
  let reduced = host.reduced();
  let on: boolean = DEDUPE.start;
  /** Deliveries sent so far, and the ones done (their result shows). */
  let sent: number = DEDUPE.deliveries.length;
  let done: number = DEDUPE.deliveries.length;
  let clock = 0;
  let trips: Trip[] = [];

  const restart = () => {
    trips = [];
    if (reduced) {
      sent = done = DEDUPE.deliveries.length;
      return;
    }
    sent = done = 0;
    clock = 0;
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      on = !on;
      restart();
      return true;
    },
    () => {
      on = !on;
      restart();
    },
  );

  return {
    tick(dt) {
      const counts = dedupe(on, done);
      attr(host.stage, "aria-checked", String(on));
      attr(store, "data-state", on ? null : "failed");
      // Store cells: IDs seen so far (only when the check runs). Ledger: one cell per payment.
      const seen = new Set<number>(DEDUPE.deliveries.slice(0, done));
      ids.forEach((cell, k) => {
        flag(cell, on && seen.has(k + 1));
      });
      const firsts = new Set<number>();
      let applied = 0;
      for (const id of DEDUPE.deliveries.slice(0, done)) {
        const again = firsts.has(id);
        firsts.add(id);
        if (again && on) continue;
        const cell = pays[applied];
        flag(cell, true);
        attr(cell ?? null, "data-twice", again ? "" : null);
        applied += 1;
      }
      for (let k = applied; k < pays.length; k++) {
        flag(pays[k], false);
        attr(pays[k] ?? null, "data-twice", null);
      }
      host.say(
        fill(kit.template, {
          deliveries: num(counts.deliveries, host.locale),
          applied: num(counts.applied, host.locale),
          doubled: num(counts.doubled, host.locale),
        }),
      );
      const pool = kit.pool(reduced, 24);
      if (!pool) return false;
      clock += dt;
      if (sent >= DEDUPE.deliveries.length) {
        if (!trips.length && clock > HOLD) restart();
      } else if (clock >= EVERY) {
        clock = 0;
        trips.push({ i: sent, leg: "deliver", s: 0 });
        sent += 1;
      }
      const keep: Trip[] = [];
      for (const trip of trips) {
        const track = tracks[trip.leg];
        trip.s += (SPEED * dt) / Math.max(1, track.length);
        // A lost ack stops halfway.
        if (trip.leg === "ack" && losesAck(trip.i) && trip.s > 0.5) continue;
        if (trip.s < 1) {
          keep.push(trip);
          continue;
        }
        if (trip.leg === "deliver") keep.push({ ...trip, leg: "check", s: 0 });
        else if (trip.leg === "check")
          keep.push({ ...trip, leg: on && isCopy(trip.i) ? "reject" : "apply", s: 0 });
        else if (trip.leg === "apply" || trip.leg === "reject") {
          done = Math.max(done, trip.i + 1);
          keep.push({ ...trip, leg: "ack", s: 0 });
        }
      }
      trips = keep;
      pool.begin();
      for (const trip of trips) {
        const back = trip.leg === "ack" || trip.leg === "reject";
        const [x, y, a] = tracks[trip.leg].at(trip.s);
        const tone =
          trip.leg === "reject"
            ? "retry"
            : trip.leg === "ack" && losesAck(trip.i)
              ? "fail"
              : trip.leg === "apply" && isCopy(trip.i)
                ? "slow"
                : "";
        pool.draw(x, y, back ? a + 180 : a, back, tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      restart();
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
