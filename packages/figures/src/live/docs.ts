import { TOP } from "../figures/layouts";
import { brandPages, DOCS, docs, docsLanes, PAGES, readPages, region } from "../models/docs";
import { fill, latency, num } from "../models/format";
import { attr, type Controller, control, type Host, Runs, stageKit } from "./core";

const SPEED = 100;
/** Screen seconds between two reads: documents serve twice the reads. */
const GAP = { tables: 0.6, documents: 0.3 } as const;
/** Seconds between the pages of one join, and how long a page stays lit. */
const STEP = 0.22;
const HIT = 0.3;
const HOT = 0.8;
/** One shared change for every this many reads. */
const WRITES = 5;

interface Join {
  pages: number[];
  next: number;
  wait: number;
}

/**
 * Reads leave the API and light the pages they touch: in tables mode three pages in turn
 * (the join), in documents mode one page. Every few reads the shared brand changes, and its
 * places turn hot: one attribute page, or four documents. A tap, Space or Enter switches.
 */
export default function docsLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const pages = Array.from({ length: PAGES }, (_, k) =>
    host.find<SVGPathElement>(`[data-page="${k}"]`),
  );
  const frames = [0, 1, 2].map((t) => host.find<SVGPathElement>(`[data-fr="${t}"]`));
  const lanes = docsLanes();
  const read = kit.track(lanes.read);
  const back = kit.track(lanes.back);
  const write = kit.track(lanes.write);
  let reduced = host.reduced();
  let documents: boolean = DOCS.start;
  const hits = new Array<number>(PAGES).fill(0);
  const hots = new Array<number>(PAGES).fill(0);
  let joins: Join[] = [];
  let clock = 0;
  let product = 0;
  let count = 0;
  const runs = new Runs();

  const still = () => {
    runs.clear();
    joins = [];
    hits.fill(0);
    hots.fill(0);
  };
  const toggle = () => {
    documents = !documents;
    still();
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      toggle();
      return true;
    },
    toggle,
  );

  const places = (n: number) =>
    fill(kit.word(n === 1 ? "place" : "places"), { n: num(n, host.locale) });

  return {
    tick(dt) {
      const model = docs(documents);
      host.say(
        fill(kit.template, {
          model: kit.word(model.model),
          reads: places(model.reads),
          read: latency(model.readMs, host.locale),
          writes: places(model.writes),
        }),
      );
      attr(host.stage, "aria-checked", String(documents));
      const pool = kit.pool(reduced, 24);
      if (pool) {
        for (let k = 0; k < PAGES; k++) {
          hits[k] = Math.max(0, (hits[k] as number) - dt);
          hots[k] = Math.max(0, (hots[k] as number) - dt);
        }
        clock -= dt;
        while (clock <= 0) {
          clock += GAP[model.model];
          if (++count % WRITES === 0) {
            runs.add({
              track: write,
              s: 0,
              back: false,
              speed: SPEED,
              tone: "slow",
              done: () => {
                for (const k of brandPages(documents)) hots[k] = HOT;
              },
            });
            continue;
          }
          const n = product++;
          runs.add({
            track: read,
            s: 0,
            back: false,
            speed: SPEED,
            done: () => joins.push({ pages: readPages(documents, n), next: 0, wait: 0 }),
          });
        }
        joins = joins.filter((join) => {
          join.wait -= dt;
          if (join.wait > 0) return true;
          const page = join.pages[join.next];
          if (page !== undefined) hits[page] = HIT;
          join.next += 1;
          join.wait = STEP;
          if (join.next < join.pages.length) return true;
          runs.add({ track: back, s: 0, back: true, speed: SPEED });
          return false;
        });
        runs.step(dt);
      }
      pages.forEach((page, k) => {
        attr(page, "data-r", documents ? "d" : region(k));
        attr(page, "data-hit", (hits[k] as number) > 0 ? "" : null);
        attr(page, "data-hot", (hots[k] as number) > 0 ? "" : null);
      });
      for (const frame of frames) attr(frame, "data-off", documents ? "" : null);
      if (!pool) return false;
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) still();
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
