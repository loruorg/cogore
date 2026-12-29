import { FLEET_LAYOUT as L, TOP } from "../figures/layouts";
import { FLEET, fleet } from "../models/chapters";
import { fill, latency, num, percent } from "../models/format";
import {
  type Controller,
  follow,
  gap,
  type Host,
  heat,
  landing,
  seeded,
  slider,
  stageKit,
  type Track,
} from "./core";

/** One mark per 90 requests. */
const SAMPLE = 1 / 90;
const SPEED = 110;
const QUEUE_CAP = 5;
const LAND = 0.4;

interface Request {
  leg: "in" | "route" | "back" | "out";
  s: number;
  server: number;
}

/**
 * Chapter 3: a load balancer sends each request to the next live server. Each server is its
 * own queue: with too few servers, requests wait in front of every one of them.
 */
export default function fleetLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const parts = L.rows.map((_, i) => host.find<SVGGElement>(`[data-k="server-${i}"]`));
  const input = kit.track(L.in);
  const output = kit.track(L.out);
  const routes: Track[] = L.routes.map((route) => kit.track(route));
  const random = seeded(9);
  const service = 1 / (FLEET.capacity * SAMPLE);
  let reduced = host.reduced();
  let count: number = FLEET.start;
  /** Landing progress per slot: 0 off the board, 1 on it. */
  const placed: number[] = L.rows.map((_, i) => (i < count ? 1 : 0));
  let warm = Math.min(1, fleet(count).util);
  let next = 0;
  let turn = 0;
  let moving: Request[] = [];
  const queues: number[][] = L.rows.map(() => []);
  const busy: number[] = L.rows.map(() => 0);

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: FLEET.min,
    max: FLEET.max,
    step: 1,
    value: count,
    text: (value) => `${num(value, host.locale)}`,
    change: (value) => {
      count = value;
    },
  });

  const simulate = (dt: number) => {
    next -= dt;
    while (next <= 0) {
      next += gap(1 / (FLEET.rate * SAMPLE), random);
      moving.push({ leg: "in", s: 0, server: 0 });
    }
    const keep: Request[] = [];
    for (const request of moving) {
      const track =
        request.leg === "in"
          ? input
          : request.leg === "out"
            ? output
            : (routes[request.server] as Track);
      request.s += (SPEED * dt) / track.length;
      if (request.s < 1) {
        keep.push(request);
        continue;
      }
      if (request.leg === "in") {
        // Round robin over the servers on the board.
        request.server = turn % count;
        turn += 1;
        request.leg = "route";
        request.s = 0;
        keep.push(request);
      } else if (request.leg === "route") {
        const queue = queues[request.server] as number[];
        if (queue.length < QUEUE_CAP) queue.push(1);
      } else if (request.leg === "back") {
        request.leg = "out";
        request.s = 0;
        keep.push(request);
      }
    }
    moving = keep;
    L.rows.forEach((_, i) => {
      const queue = queues[i] as number[];
      if (i >= count) queue.length = 0;
      if ((busy[i] as number) > 0) {
        busy[i] = (busy[i] as number) - dt;
        if ((busy[i] as number) <= 0) moving.push({ leg: "back", s: 0, server: i });
      }
      if ((busy[i] as number) <= 0 && queue.length) {
        queue.shift();
        busy[i] = gap(service, random);
      }
    });
  };

  return {
    tick(dt) {
      const model = fleet(count);
      warm = reduced ? Math.min(1, model.util) : follow(warm, Math.min(1, model.util), dt, 0.5);
      let settling = false;
      parts.forEach((part, i) => {
        const target = i < count ? 1 : 0;
        const value = reduced
          ? target
          : Math.min(
              1,
              Math.max(
                0,
                (placed[i] as number) + Math.sign(target - (placed[i] as number)) * (dt / LAND),
              ),
            );
        placed[i] = value;
        if (value !== target) settling = true;
        if (part) {
          landing(host.cam, part, value);
          heat(part, warm);
        }
      });
      host.say(
        fill(kit.template, {
          servers: num(count, host.locale),
          util: percent(Math.min(model.util, 9.99), host.locale),
          p99: Number.isFinite(model.p99Ms) ? latency(model.p99Ms, host.locale) : kit.word("over"),
        }),
      );
      const pool = kit.pool(reduced);
      if (!pool) return settling;
      simulate(dt);
      pool.begin();
      for (const request of moving) {
        if (request.leg === "route" || request.leg === "back") {
          const track = routes[request.server] as Track;
          const [x, y, a] = track.at(request.leg === "back" ? 1 - request.s : request.s);
          pool.draw(x, y, request.leg === "back" ? a + 180 : a, request.leg === "back");
        } else {
          const [x, y, a] = (request.leg === "in" ? input : output).at(request.s);
          pool.draw(x, y, a, request.leg === "out");
        }
      }
      queues.forEach((queue, i) => {
        const track = routes[i] as Track;
        queue.forEach((_, rank) => {
          const [x, y, a] = track.at(1 - (rank * 3.6 + 2) / track.length);
          pool.draw(x, y, a, false, rank > 1 ? "slow" : "");
        });
      });
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        moving = [];
        for (const queue of queues) queue.length = 0;
      }
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
