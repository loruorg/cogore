import { CACHING_LAYOUT as L, TOP } from "../figures/layouts";
import { CACHE, caching, dbHeat } from "../models/chapters";
import { fill, latency, num, percent } from "../models/format";
import {
  type Controller,
  flag,
  follow,
  gap,
  type Host,
  heat,
  seeded,
  slider,
  stageKit,
} from "./core";

const SPEED = 100;
/** Cache sizes in cells, on a doubling scale: the curve flattens as the cache grows. */
const SIZES = [1, 2, 4, 8, 16, 32];

interface Read {
  s: number;
  back: boolean;
  hit: boolean;
  wait: number;
}

/** Chapter 2: hits turn back at the cache; misses run on to the database and back. */
export default function cachingLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const db = host.find<SVGGElement>('[data-k="db"]');
  const cells = host.all<SVGPathElement>("[data-cell]");
  const req = kit.track(L.req);
  const resp = kit.track(L.resp);
  const [from = 0, to = 1] = L.req.map(([x]) => x);
  const hitAt = (L.hitX - from) / (to - from);
  const random = seeded(3);
  let reduced = host.reduced();
  let size = SIZES.indexOf(CACHE.start);
  let warm = dbHeat(caching(CACHE.start).hit);
  let next = 0;
  let reads: Read[] = [];

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: SIZES.length - 1,
    step: 1,
    value: size,
    text: (value) => `${num(caching(SIZES[value] ?? 1).kept, host.locale)} keys`,
    change: (value) => {
      size = value;
    },
  });

  return {
    tick(dt) {
      const cellCount = SIZES[size] ?? 1;
      const model = caching(cellCount);
      warm = reduced ? dbHeat(model.hit) : follow(warm, dbHeat(model.hit), dt, 0.6);
      heat(db, warm);
      cells.forEach((cell, i) => {
        flag(cell, i < cellCount);
      });
      host.say(
        fill(kit.template, {
          keys: num(model.kept, host.locale),
          hit: percent(model.hit, host.locale),
          mean: latency(model.meanMs, host.locale),
        }),
      );
      const pool = kit.pool(reduced);
      if (!pool) return false;
      next -= dt;
      while (next <= 0) {
        next += gap(0.16, random);
        reads.push({ s: 0, back: false, hit: random() < model.hit, wait: 0 });
      }
      const keep: Read[] = [];
      for (const read of reads) {
        if (read.wait > 0) {
          read.wait -= dt;
          keep.push(read);
          continue;
        }
        const before = read.s;
        read.s += (SPEED * dt) / (read.back ? resp.length : req.length);
        if (!read.back && read.hit && before < hitAt && read.s >= hitAt) {
          read.back = true;
          read.s = 1 - hitAt;
        } else if (!read.back && read.s >= 1) {
          read.back = true;
          read.s = 0;
          read.wait = 0.12 + 0.5 * warm;
        } else if (read.back && read.s >= 1) continue;
        keep.push(read);
      }
      reads = keep;
      pool.begin();
      for (const read of reads) {
        if (read.wait > 0 && read.back && read.s === 0) continue;
        const [x, y, a] = (read.back ? resp : req).at(read.s);
        pool.draw(x, y, a, read.back);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) reads = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
