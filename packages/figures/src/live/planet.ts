import { PLANET_LAYOUT as L, PLANET } from "../figures/layouts";
import type { Vec3 } from "../iso";
import { fill, latency, num } from "../models/format";
import { DEFAULT_ROUTE, ROUTES, route } from "../models/planet";
import { type Controller, flag, type Host, slider, stageKit, Track } from "./core";

/** Seconds of motion per millisecond of light time: the race is slowed 60 times. */
const SCALE = 0.06;
/** All four paths start a pulse together this often, so the race is easy to compare. */
const EVERY = 2.6;

interface Pulse {
  route: number;
  s: number;
}

/**
 * Chapter 8 and the Light levels: one pulse leaves each city pair at the same instant on every
 * path and runs at the speed of its medium. The readout names one path; arrows or a tap pick it.
 */
export default function planetLive(host: Host): Controller {
  const kit = stageKit(host, PLANET.top);
  const { cam } = host;
  const top = PLANET.top;
  const flat = (points: readonly (readonly [number, number])[], z: number): Vec3[] =>
    points.map(([x, y]) => [x, y, z]);
  const { chicago, newYork, london } = L.cities;
  const towerTop = top + L.towerHeight + 0.6;
  const tracks: Record<(typeof ROUTES)[number]["id"], Track> = {
    "land-fiber": new Track(cam, flat(L.landFiber, top + 0.3)),
    "land-microwave": new Track(cam, [
      [chicago[0], chicago[1], top + 2],
      ...L.towers.map(([x, y]): Vec3 => [x, y, towerTop]),
      [newYork[0], newYork[1], top + 2],
    ]),
    "sea-fiber": new Track(cam, flat(L.seaFiber, top + 0.3)),
    "sea-laser": new Track(cam, [
      [newYork[0], newYork[1], top + 2],
      ...flat(L.strip, PLANET.orbit + 0.1),
      [london[0], london[1], top + 2],
    ]),
  };
  const paths = ROUTES.map((item) => host.find<SVGPathElement>(`[data-route="${item.id}"]`));
  let reduced = host.reduced();
  let chosen = ROUTES.findIndex((item) => item.id === DEFAULT_ROUTE);
  let clock = EVERY - 0.3;
  let pulses: Pulse[] = [];

  const name = (index: number) => {
    const id = ROUTES[index]?.id ?? DEFAULT_ROUTE;
    return kit.word(id) || id;
  };
  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: ROUTES.length - 1,
    step: 1,
    value: chosen,
    text: name,
    change: (value) => {
      chosen = value;
    },
  });

  return {
    tick(dt) {
      paths.forEach((path, i) => {
        flag(path, i === chosen);
      });
      const id = ROUTES[chosen]?.id ?? DEFAULT_ROUTE;
      const result = route(id);
      host.say(
        fill(kit.template, {
          route: name(chosen),
          km: num(result.km, host.locale),
          ms: latency(result.ms, host.locale),
        }),
      );
      const pool = kit.pool(reduced, 8);
      if (!pool) return false;
      clock += dt;
      if (clock >= EVERY) {
        clock = 0;
        pulses = ROUTES.map((_, i) => ({ route: i, s: 0 }));
      }
      pool.begin();
      pulses = pulses.filter((pulse) => {
        const item = ROUTES[pulse.route];
        if (!item) return false;
        pulse.s += dt / (route(item.id).ms * SCALE);
        if (pulse.s >= 1) return false;
        const [x, y, a] = tracks[item.id].at(pulse.s);
        pool.draw(x, y, a, false, pulse.route === chosen ? "" : "back");
        return true;
      });
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) pulses = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
