import { SHARDS_LAYOUT as L, TOP } from "../figures/layouts";
import { SHARDS, shardHeat, shardLoads } from "../models/chapters";
import { fill, percent } from "../models/format";
import {
  type Controller,
  follow,
  gap,
  type Host,
  heat,
  seeded,
  slider,
  stageKit,
  type Track,
} from "./core";

const SPEED = 110;
/** Marks per second at the full rate. */
const MARKS = 9;

interface Request {
  leg: "in" | "route" | "back" | "out";
  s: number;
  shard: number;
}

/**
 * Chapter 7: the router hashes each key to one of four shards. A hot key sends its share of
 * all traffic to one shard, which heats while the others stay cool.
 */
export default function partitionsLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const shards = L.rows.map((_, i) => host.find<SVGGElement>(`[data-k="shard-${i}"]`));
  const input = kit.track(L.in);
  const output = kit.track(L.out);
  const routes: Track[] = L.routes.map((route) => kit.track(route));
  const random = seeded(6);
  let reduced = host.reduced();
  let skew: number = SHARDS.start;
  const warm = shardLoads(skew).map(shardHeat);
  let next = 0;
  let moving: Request[] = [];

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: SHARDS.max,
    step: 0.1,
    value: skew,
    text: (value) => percent(value, host.locale),
    change: (value) => {
      skew = value;
    },
  });

  const pick = () => {
    const loads = shardLoads(skew);
    const total = loads.reduce((sum, load) => sum + load, 0);
    let roll = random() * total;
    for (let i = 0; i < loads.length; i++) {
      roll -= loads[i] as number;
      if (roll <= 0) return i;
    }
    return loads.length - 1;
  };

  return {
    tick(dt) {
      const loads = shardLoads(skew);
      shards.forEach((part, i) => {
        const target = shardHeat(loads[i] ?? 0);
        warm[i] = reduced ? target : follow(warm[i] ?? 0, target, dt, 0.6);
        heat(part, warm[i] ?? 0);
      });
      host.say(
        fill(kit.template, {
          share: percent(skew, host.locale),
          util: percent(Math.max(...loads), host.locale),
        }),
      );
      const pool = kit.pool(reduced);
      if (!pool) return false;
      next -= dt;
      while (next <= 0) {
        next += gap(1 / MARKS, random);
        moving.push({ leg: "in", s: 0, shard: 0 });
      }
      moving = moving.filter((request) => {
        const track =
          request.leg === "in"
            ? input
            : request.leg === "out"
              ? output
              : (routes[request.shard] as Track);
        request.s += (SPEED * dt) / track.length;
        if (request.s < 1) return true;
        request.s = 0;
        if (request.leg === "in") {
          request.leg = "route";
          request.shard = pick();
        } else if (request.leg === "route") request.leg = "back";
        else if (request.leg === "back") request.leg = "out";
        else return false;
        return true;
      });
      pool.begin();
      for (const request of moving) {
        if (request.leg === "route" || request.leg === "back") {
          const back = request.leg === "back";
          const [x, y, a] = (routes[request.shard] as Track).at(back ? 1 - request.s : request.s);
          pool.draw(x, y, back ? a + 180 : a, back);
        } else {
          const [x, y, a] = (request.leg === "in" ? input : output).at(request.s);
          pool.draw(x, y, a, request.leg === "out");
        }
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) moving = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
