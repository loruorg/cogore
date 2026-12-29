import { TOP } from "../figures/layouts";
import { DUEL, duel, duelLane, DUEL_LAYOUT as L } from "../models/duel";
import { fill, num } from "../models/format";
import {
  attr,
  type Controller,
  follow,
  type Host,
  heat,
  landing,
  seeded,
  stageKit,
  type Track,
} from "./core";
import { modeControl } from "./kit4";

const SPEED = 80;
const EVERY = 0.4;
const LAND = 0.4;
const HIT = 0.8;

interface Mark {
  row: 0 | 1;
  leg: 0 | 1;
  s: number;
  back: boolean;
  hit: boolean;
  tone: string;
}

/**
 * The same requests reach both boards (one seed). Board A answers most of them at its cache.
 * Board B changes with the mode; without a cache its database overloads and the requests fail.
 * The score strips fill to each board's composite score; the winner's strip is gold.
 */
export default function duelLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const parts = {
    cache: host.find<SVGGElement>('[data-k="cache-b"]'),
    db: host.find<SVGGElement>('[data-k="db-b"]'),
    small: host.find<SVGGElement>('[data-k="small-b"]'),
    spare: host.find<SVGGElement>('[data-k="spare-b"]'),
  };
  const lamp = parts.db?.querySelector<SVGPathElement>("[data-lamp]") ?? null;
  const cells = [0, 1].map((r) =>
    Array.from({ length: L.strip.cells }, (_, k) =>
      host.find<SVGPathElement>(`[data-sc="${r}-${k}"]`),
    ),
  );
  const split = (r: number): [Track, Track] => {
    const lane = duelLane(r);
    const cut = L.cache.x - 3.2;
    const head = lane.filter(([x]) => x < cut);
    const y = L.rows[r] ?? 0;
    return [
      kit.track([...head, [cut, y]]),
      kit.track([[cut, y], lane[lane.length - 1] as [number, number]]),
    ];
  };
  const tracks = [split(0), split(1)];
  const random = seeded(17);
  let reduced = host.reduced();
  let mode: number = DUEL.start;
  const placed = { cache: 1, db: 0, small: 1, spare: 0 };
  const show = () => ({
    cache: mode === 0 ? 0 : 1,
    db: mode === 2 ? 0 : 1,
    small: mode === 2 ? 1 : 0,
    spare: mode === 1 ? 1 : 0,
  });
  Object.assign(placed, show());
  let warm = mode === 0 ? 1 : 0;
  let marks: Mark[] = [];
  let next = 0;
  const control = modeControl(
    host,
    DUEL.b.length,
    mode,
    (value) => {
      mode = value;
    },
    (value) => kit.word(`m${value}`),
  );

  return {
    tick(dt) {
      let settling = false;
      const target = show();
      for (const key of ["cache", "db", "small", "spare"] as const) {
        const from = placed[key];
        const value = reduced
          ? target[key]
          : Math.min(1, Math.max(0, from + Math.sign(target[key] - from) * (dt / LAND)));
        placed[key] = value;
        if (value !== target[key]) settling = true;
        const part = parts[key];
        if (part) landing(host.cam, part, value);
      }
      const hot = mode === 0 ? 1 : 0;
      warm = reduced ? hot : follow(warm, hot, dt, 0.5);
      if (warm !== hot) settling = true;
      heat(parts.db, warm);
      attr(lamp, "data-state", mode === 0 ? "hot" : null);
      const result = duel(mode);
      [result.a, result.b].forEach((score, r) => {
        const lit = Math.round(score / 100);
        const win = result.winner === (r === 0 ? "a" : "b");
        (cells[r] ?? []).forEach((cell, k) => {
          attr(cell, "data-on", k < lit ? "" : null);
          attr(cell, "data-win", win && k < lit ? "" : null);
        });
      });
      host.say(
        fill(kit.template, {
          mode: kit.word(`m${mode}`),
          a: num(result.a, host.locale),
          b: num(result.b, host.locale),
          result: kit.word(result.winner),
        }),
      );
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      next -= dt;
      if (next <= 0) {
        next += EVERY;
        // One seed: the same request reaches both boards.
        const hit = random() < HIT;
        marks.push({ row: 0, leg: 0, s: 0, back: false, hit, tone: "" });
        marks.push({ row: 1, leg: 0, s: 0, back: false, hit: hit && mode !== 0, tone: "" });
      }
      marks = marks.filter((mark) => {
        const track = tracks[mark.row]?.[mark.leg] as Track;
        mark.s += (SPEED * dt) / Math.max(1, track.length);
        if (mark.s < 1) return true;
        if (!mark.back) {
          if (mark.leg === 0 && !mark.hit) {
            mark.leg = 1;
            mark.s = 0;
            return true;
          }
          if (mark.leg === 1 && mark.row === 1 && mode === 0) return false;
          mark.back = true;
          mark.s = 0;
          return true;
        }
        if (mark.leg === 1) {
          mark.leg = 0;
          mark.s = 0;
          return true;
        }
        return false;
      });
      pool.begin();
      for (const mark of marks) {
        const track = tracks[mark.row]?.[mark.leg] as Track;
        const [x, y, a] = track.at(mark.back ? 1 - mark.s : mark.s);
        const failing = mark.row === 1 && mode === 0 && mark.leg === 1 && mark.s > 0.85;
        pool.draw(x, y, mark.back ? a + 180 : a, mark.back, failing ? "fail" : mark.tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) marks = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
