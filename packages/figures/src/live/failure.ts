import { FAILURE_LAYOUT as L, TOP } from "../figures/layouts";
import { availability, FAILURE } from "../models/chapters";
import { fill, nines, num } from "../models/format";
import {
  attr,
  type Controller,
  clamp,
  control,
  gap,
  type Host,
  seeded,
  stageKit,
  type Track,
} from "./core";

const SPEED = 110;
const CRACK = 0.16;

interface Request {
  leg: "in" | "route" | "back" | "out";
  s: number;
  replica: number;
  failed?: boolean;
}

/**
 * Chapter 5: three replicas on three power islands. A tap fails the next one (crack,
 * desaturated body, dark trace); traffic moves to the others; the fourth tap heals all.
 */
export default function failureLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const replicas = L.rows.map((_, i) => host.find<SVGGElement>(`[data-k="replica-${i}"]`));
  const cracks = replicas.map(
    (part) => part?.querySelector<SVGPathElement>('[data-k="crack"]') ?? null,
  );
  const traces = L.rows.map((_, i) => host.find<SVGPathElement>(`[data-route="${i}"]`));
  const input = kit.track(L.in);
  const output = kit.track(L.out);
  const routes: Track[] = L.routes.map((route) => kit.track(route));
  const random = seeded(8);
  let reduced = host.reduced();
  const down = L.rows.map(() => false);
  const drawn = L.rows.map(() => 0);
  let next = 0;
  let moving: Request[] = [];

  const live = () => down.filter((value) => !value).length;
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      press();
      return true;
    },
    () => press(),
  );
  const press = () => {
    const index = down.indexOf(false);
    if (index < 0) down.fill(false);
    else down[index] = true;
  };

  return {
    tick(dt) {
      let settling = false;
      replicas.forEach((part, i) => {
        const target = down[i] ? 1 : 0;
        const value = reduced ? target : clamp((drawn[i] as number) + (target ? dt : -dt) / CRACK);
        drawn[i] = value;
        if (value !== target) settling = true;
        attr(cracks[i], "stroke-dasharray", `${value.toFixed(3)} 1`);
        attr(part, "data-state", down[i] ? "failed" : null);
        traces[i]?.classList.toggle("tr-off", Boolean(down[i]));
      });
      const up = live();
      host.say(
        fill(kit.template, {
          live: num(up, host.locale),
          total: num(FAILURE.replicas, host.locale),
          avail: nines(availability(up), host.locale),
        }),
      );
      const pool = kit.pool(reduced);
      if (!pool) return settling;
      next -= dt;
      while (next <= 0) {
        next += gap(0.2, random);
        moving.push({ leg: "in", s: 0, replica: 0 });
      }
      const keep: Request[] = [];
      for (const request of moving) {
        const track =
          request.leg === "in"
            ? input
            : request.leg === "out"
              ? output
              : (routes[request.replica] as Track);
        request.s += (SPEED * dt) / track.length;
        if (request.s < 1) {
          keep.push(request);
          continue;
        }
        if (request.leg === "in") {
          const choices = down.flatMap((value, i) => (value ? [] : [i]));
          if (!choices.length) {
            // Nothing is up: the request fails at the balancer.
            request.leg = "out";
            request.failed = true;
          } else {
            request.leg = "route";
            request.replica = choices[Math.floor(random() * choices.length)] as number;
          }
          request.s = 0;
          keep.push(request);
        } else if (request.leg === "route") {
          request.leg = "back";
          request.s = 0;
          keep.push(request);
        } else if (request.leg === "back") {
          request.leg = "out";
          request.s = 0;
          keep.push(request);
        }
      }
      moving = keep;
      pool.begin();
      for (const request of moving) {
        if (request.leg === "route" || request.leg === "back") {
          const track = routes[request.replica] as Track;
          const back = request.leg === "back";
          const [x, y, a] = track.at(back ? 1 - request.s : request.s);
          pool.draw(x, y, back ? a + 180 : a, back);
        } else {
          const [x, y, a] = (request.leg === "in" ? input : output).at(request.s);
          pool.draw(x, y, a, request.leg === "out", request.failed ? "fail" : "");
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
      release();
      kit.restore();
    },
  };
}
