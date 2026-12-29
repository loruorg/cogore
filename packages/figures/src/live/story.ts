import { STORY_LAYOUT as L } from "../figures/story-layout";
import type { Vec3 } from "../iso";
import { fill, latency, percent } from "../models/format";
import { dbLoad, heatOf, p99, queueSegments, STORY } from "../models/story";
import {
  attr,
  type Controller,
  clamp,
  control,
  easeInOut,
  easeOut,
  flag,
  follow,
  type Host,
  MarkPool,
  offset,
  seeded,
  heat as setHeat,
  Track,
} from "./core";

/** Seconds. */
const FLIGHT = 1.3;
const SPAWN = 0.18;
/** One Postgres answer per this many seconds of marks: arrivals x rate / capacity. */
const SERVICE = (SPAWN * STORY.capacity) / STORY.rate;
const SPEED = 120; // view-box units per second
const QUEUE_CAP = 10;
const PAD_STEP = 0.09;
const PAD_STAGGER = 0.018;
const ENERGIZE = 0.28;
const TOUR = { hold: 3.2, melt: 4.4 };
const RESUME = 8;

interface Mark {
  leg: "req" | "resp";
  s: number;
  hit: boolean;
  waited: number;
  drop?: number;
}

type Place = "board" | "out" | "home" | "in";

/**
 * The landing story. The tour pulls the cache off the board, Postgres melts, the tour
 * places the cache back and Postgres cools. A tap or Space does the same by hand.
 */
export default function story(host: Host): Controller {
  const { cam } = host;
  const cache = host.find<SVGGElement>('[data-k="cache"]');
  const air = host.find<SVGGElement>('[data-k="air"]');
  const db = host.find<SVGGElement>('[data-k="db"]');
  const layer = host.find<SVGGElement>('[data-k="marks"]');
  const crack = host.find<SVGPathElement>('[data-k="crack"]');
  const energize = host.find<SVGPathElement>('[data-k="energize"]');
  const pads = host.all<SVGPathElement>("[data-pad]");
  const segments = host.all<SVGPathElement>('[data-q="db"]');
  const steps = [...host.root.querySelectorAll<HTMLElement>("[data-story-step]")];
  const template = host.root.querySelector<HTMLElement>("[data-fx-readout]")?.dataset.template;
  if (!cache || !air || !db || !layer) return { tick: () => false };
  const slot = document.createComment("cache");
  cache.before(slot);

  const top = L.boardTop;
  const req = new Track(cam, [
    [L.jackX, L.reqY, top + 0.3],
    [L.dbX, L.reqY, top + 0.3],
  ]);
  const resp = new Track(cam, [
    [L.dbX, L.respY, top + 0.3],
    [L.jackX, L.respY, top + 0.3],
  ]);
  const span = L.dbX - L.jackX;
  const hitAt = (L.cacheInX - L.jackX) / span;
  // The static marks stay for reduced motion; the pool replaces them while traffic runs.
  const still = layer.innerHTML;
  let pool: MarkPool | null = null;
  const random = seeded(11);

  let reduced = host.reduced();
  let on = true;
  let place: Place = "board";
  /** Flight progress 0 to 1 (out: board to home, in: home to board). */
  let flight = 0;
  let landedAt = -1;
  let clock = 0;
  let heat = heatOf(dbLoad(true));
  let shown = Math.log(p99(true));
  let crackDrawn = 0;
  let spawnIn = 0;
  let serveIn = SERVICE;
  let marks: Mark[] = [];
  let queue: Mark[] = [];
  let touring = !reduced;
  let tourPhase: "hold" | "melt" = "hold";
  let tourClock = 0;
  let idle = 0;

  const home: Vec3 = L.home;
  /** World offset of the cache from its footprint for a flight value from board (0) to home (1). */
  const pathAt = (p: number): Vec3 => {
    const rise = easeOut(clamp(p / 0.22));
    const glide = easeInOut(clamp((p - 0.18) / 0.64));
    const drop = easeOut(clamp((p - 0.8) / 0.2));
    const z0 = 0;
    const z1 = home[2];
    const lifted = L.lift + 4 * Math.sin(Math.PI * glide);
    const z = p < 0.8 ? z0 + (lifted - z0) * rise : lifted + (z1 - lifted) * drop;
    return [home[0] * glide, home[1] * glide, p >= 1 ? z1 : z];
  };

  const toggle = () => {
    if (place === "board") {
      launch("out");
    } else if (place === "home") {
      launch("in");
    } else {
      // Reverse a flight in the air.
      place = place === "out" ? "in" : "out";
      flight = 1 - flight;
    }
  };
  const launch = (direction: "out" | "in") => {
    place = direction;
    flight = 0;
    air.append(cache);
    if (direction === "out") {
      on = false;
      landedAt = -1;
      for (const pad of pads) pad.setAttribute("class", "pd-bare");
    }
    if (reduced) finish();
  };
  const finish = () => {
    if (place === "out") {
      place = "home";
      cache.setAttribute("transform", offset(cam, pathAt(1)));
    } else if (place === "in") {
      place = "board";
      slot.after(cache);
      cache.removeAttribute("transform");
      on = true;
      landedAt = clock;
      if (reduced) for (const pad of pads) pad.setAttribute("class", "pd");
    }
  };

  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      takeOver();
      toggle();
      return true;
    },
    () => {
      takeOver();
      toggle();
    },
  );
  const takeOver = () => {
    touring = false;
    idle = 0;
  };
  const sync = () => attr(host.stage, "aria-checked", String(place === "board" || place === "in"));

  const tour = (dt: number) => {
    if (!touring) {
      idle += dt;
      if (!reduced && idle > RESUME && (place === "board" || place === "home")) {
        touring = true;
        tourPhase = place === "board" ? "hold" : "melt";
        tourClock = 0;
      }
      return;
    }
    if (place === "out" || place === "in") return;
    tourClock += dt;
    if (tourPhase === "hold" && tourClock > TOUR.hold) {
      tourPhase = "melt";
      tourClock = 0;
      launch("out");
    } else if (tourPhase === "melt" && tourClock > TOUR.melt + FLIGHT) {
      tourPhase = "hold";
      tourClock = 0;
      launch("in");
    }
  };

  const traffic = (dt: number) => {
    spawnIn -= dt;
    if (spawnIn <= 0) {
      spawnIn += SPAWN;
      marks.push({ leg: "req", s: 0, hit: random() < STORY.hit, waited: 0 });
    }
    const reqStep = (SPEED * dt) / req.length;
    const respStep = (SPEED * dt) / resp.length;
    const next: Mark[] = [];
    for (const mark of marks) {
      if (mark.drop !== undefined) {
        mark.drop += dt;
        if (mark.drop < 0.16) next.push(mark);
        continue;
      }
      if (mark.leg === "req") {
        const before = mark.s;
        mark.s += reqStep;
        if (on && mark.hit && before < hitAt && mark.s >= hitAt) {
          // A hit turns back at the cache and returns on the response lane.
          mark.leg = "resp";
          mark.s = 1 - hitAt;
        } else if (mark.s >= 1) {
          if (queue.length >= QUEUE_CAP) {
            mark.drop = 0;
            mark.s = 1 - (QUEUE_CAP * 3.2) / req.length;
            next.push(mark);
            continue;
          }
          queue.push(mark);
          continue;
        }
      } else {
        mark.s += respStep;
        if (mark.s >= 1) continue;
      }
      next.push(mark);
    }
    // Postgres serves one waiting read per SERVICE seconds.
    if (queue.length) {
      serveIn -= dt;
      for (const mark of queue) mark.waited += dt;
      if (serveIn <= 0) {
        serveIn += SERVICE;
        const served = queue.shift() as Mark;
        served.leg = "resp";
        served.s = 0;
        next.push(served);
      }
    } else serveIn = SERVICE;
    marks = next;
  };

  const drawMarks = () => {
    if (reduced) {
      if (pool) {
        layer.innerHTML = still;
        pool = null;
      }
      return;
    }
    pool ??= new MarkPool(layer, 48);
    pool.begin();
    for (const mark of marks) {
      const track = mark.leg === "req" ? req : resp;
      const [x, y, a] = track.at(mark.s);
      if (mark.drop !== undefined) pool?.draw(x, y, a, false, "fail", 1 - mark.drop / 0.16);
      else pool?.draw(x, y, a, mark.leg === "resp", mark.waited > 0.6 ? "slow" : "");
    }
    // Waiting reads stack back from the Postgres pad.
    queue.forEach((mark, rank) => {
      const [x, y, a] = req.at(1 - (rank * 3.2 + 1.5) / req.length);
      pool?.draw(x, y, a, false, mark.waited > 0.6 ? "slow" : "");
    });
    pool.end();
  };

  const paint = () => {
    if (place === "out" || place === "in") {
      const p = place === "out" ? flight : 1 - flight;
      cache.setAttribute("transform", offset(cam, pathAt(p)));
    }
    const since = landedAt < 0 ? -1 : clock - landedAt;
    pads.forEach((pad, i) => {
      if (since < 0) return;
      const soldered = reduced || since >= i * (PAD_STEP + PAD_STAGGER);
      const name = soldered ? "pd" : "pd-bare";
      if (pad.getAttribute("class") !== name) pad.setAttribute("class", name);
    });
    if (energize) {
      const run = pads.length * (PAD_STEP + PAD_STAGGER);
      const p = since < 0 || reduced ? 0 : clamp((since - run) / ENERGIZE);
      const fade = since < 0 || reduced ? 0 : 1 - clamp((since - run - ENERGIZE) / 0.2);
      attr(energize, "stroke-dasharray", `${p.toFixed(3)} 1`);
      attr(energize, "opacity", fade.toFixed(2));
    }
    setHeat(db, heat);
    attr(crack, "stroke-dasharray", `${crackDrawn.toFixed(3)} 1`);
    const ms = Math.exp(shown);
    const lit = queueSegments(ms);
    segments.forEach((segment, i) => {
      flag(segment, i < lit);
    });
    const load = dbLoad(on);
    host.say(
      fill(template ?? "p99 {p99} · {load}", {
        p99: latency(ms, host.locale),
        load: percent(load, host.locale),
      }),
    );
    // The four captions follow the story.
    const active =
      place === "in" || (place === "home" && heat > 0.5)
        ? 2
        : place === "out" || place === "home"
          ? heat > 0.5
            ? 1
            : 0
          : 3;
    steps.forEach((step, i) => {
      attr(step, "data-state", i < active ? "done" : i === active ? "active" : "next");
    });
    sync();
  };

  sync();
  return {
    tick(dt) {
      clock += dt;
      tour(dt);
      if (place === "out" || place === "in") {
        flight = Math.min(1, flight + dt / FLIGHT);
        if (flight >= 1) finish();
      }
      const target = heatOf(dbLoad(on));
      if (reduced) {
        heat = target;
        shown = Math.log(p99(on));
      } else {
        heat = follow(heat, target, dt, target > heat ? 0.9 : 0.6);
        shown = follow(shown, Math.log(p99(on)), dt, 0.8);
        traffic(dt);
      }
      crackDrawn = reduced
        ? heat > 0.86
          ? 1
          : 0
        : clamp(crackDrawn + (heat > 0.86 ? dt : -dt) / 0.16);
      paint();
      drawMarks();
      // Reduced motion: no loop, only the frames after input.
      if (reduced) return place === "out" || place === "in";
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        touring = false;
        marks = [];
        queue = [];
        if (place === "out" || place === "in") finish();
      }
    },
    destroy() {
      release();
      layer.innerHTML = still;
      slot.after(cache);
      slot.remove();
    },
  };
}
