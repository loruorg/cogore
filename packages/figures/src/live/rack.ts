import { RACK_LAYOUT as L } from "../figures/layouts";
import { fill, kilowatts } from "../models/format";
import { RACK, rackFeeds } from "../models/rack";
import {
  attr,
  type Controller,
  control,
  follow,
  type Host,
  heat,
  seeded,
  stageKit,
  Track,
} from "./core";

const SPEED = 70;
/** Seconds feed B runs over its limit before its breaker opens. */
const TRIP_AFTER = 1;

interface Spark {
  track: Track;
  s: number;
}

/**
 * The Metal levels: tap or Space cuts feed A; arrow keys change the power each server draws.
 * Feed B then carries everything. Over its limit for a second, its breaker opens and the rack
 * goes dark.
 */
export default function rackLive(host: Host): Controller {
  const kit = stageKit(host, 0);
  const { cam } = host;
  const servers = Array.from({ length: L.servers }, (_, i) =>
    host.find<SVGGElement>(`[data-k="server-${i}"]`),
  );
  const lamps = servers.map((part) => part?.querySelector<SVGPathElement>("[data-lamp]") ?? null);
  const pduA = host.find<SVGGElement>('[data-k="pdu-a"]');
  const pduB = host.find<SVGGElement>('[data-k="pdu-b"]');
  const feedA = host.all<SVGPathElement>('[data-feed="a"]');
  const feedB = host.all<SVGPathElement>('[data-feed="b"]');
  const tracksA = [
    new Track(cam, [...L.feedA].reverse()),
    ...Array.from({ length: L.servers }, (_, i) => new Track(cam, [...L.cordA(i)].reverse())),
  ];
  const tracksB = [
    new Track(cam, [...L.feedB].reverse()),
    ...Array.from({ length: L.servers }, (_, i) => new Track(cam, [...L.cordB(i)].reverse())),
  ];
  const random = seeded(2);
  let reduced = host.reduced();
  let aOn = true;
  let watts: number = RACK.startW;
  let over = 0;
  let tripped = false;
  let warm = watts / RACK.maxW;
  let sparks: Spark[] = [];
  let nextA = 0;
  let nextB = 0;

  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        toggle();
        return true;
      }
      const step =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!step) return false;
      watts = Math.min(RACK.maxW, Math.max(RACK.minW, watts + step * RACK.stepW));
      return true;
    },
    () => toggle(),
  );
  const toggle = () => {
    if (tripped) {
      // Reset: both feeds back, breaker closed.
      tripped = false;
      aOn = true;
      over = 0;
    } else aOn = !aOn;
  };

  return {
    tick(dt) {
      const feeds = rackFeeds(watts, aOn);
      // The breaker on the feed that carries everything opens after a second over its limit.
      if (!tripped && feeds.tripped) {
        over += dt;
        if (reduced || over >= TRIP_AFTER) tripped = true;
      } else if (!feeds.tripped) over = 0;
      const live = !tripped;
      attr(host.stage, "aria-checked", String(aOn));
      warm = reduced ? watts / RACK.maxW : follow(warm, live ? watts / RACK.maxW : 0, dt, 0.5);
      servers.forEach((part, i) => {
        if (!part) return;
        heat(part, warm * 0.25);
        attr(part, "data-state", live ? null : "failed");
        attr(lamps[i], "data-state", live ? null : "off");
      });
      for (const [pdu, on] of [
        [pduA, aOn && live],
        [pduB, live],
      ] as const)
        attr(pdu, "data-state", on ? null : "failed");
      for (const path of feedA) path.toggleAttribute("data-off", !(aOn && live));
      for (const path of feedB) path.toggleAttribute("data-off", !live);
      const each = rackFeeds(watts, aOn);
      const a =
        aOn && live
          ? kilowatts(each.total / (aOn ? 2 : 1), host.locale)
          : kit.word(tripped ? "tripped" : "off");
      const b = live
        ? kilowatts(aOn ? each.total / 2 : each.total, host.locale)
        : kit.word("tripped");
      host.say(fill(kit.template, { a, b, limit: kilowatts(RACK.feedLimitW, host.locale) }));
      const pool = kit.pool(reduced, 40);
      if (!pool) return !tripped && feeds.tripped;
      // Power marks: their rate follows the watts on each feed.
      const rateA = aOn && live ? each.total / (aOn ? 2 : 1) / 600 : 0;
      const rateB = live ? (aOn ? each.total / 2 : each.total) / 600 : 0;
      nextA -= dt * rateA;
      nextB -= dt * rateB;
      while (nextA <= 0 && rateA > 0) {
        nextA += 1;
        sparks.push({ track: tracksA[0] as Track, s: 0 });
      }
      while (nextB <= 0 && rateB > 0) {
        nextB += 1;
        sparks.push({ track: tracksB[0] as Track, s: 0 });
      }
      const keep: Spark[] = [];
      for (const spark of sparks) {
        spark.s += (SPEED * dt) / spark.track.length;
        if (spark.s < 1) {
          keep.push(spark);
          continue;
        }
        // From the PDU, the energy goes on along one server cord.
        const set = tracksA.includes(spark.track) ? tracksA : tracksB;
        if (spark.track === set[0] && live) {
          const cord = set[1 + Math.floor(random() * L.servers)];
          if (cord) keep.push({ track: cord, s: 0 });
        }
      }
      sparks = keep.filter((spark) => (tracksA.includes(spark.track) ? aOn && live : live));
      pool.begin();
      for (const spark of sparks) {
        const [x, y, angle] = spark.track.at(spark.s);
        pool.draw(x, y, angle, true);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) sparks = [];
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
