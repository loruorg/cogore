import { TOP } from "../figures/layouts";
import { fill } from "../models/format";
import { readSet } from "../models/sets";
import {
  SPREAD_LAYOUT as L,
  placeRoute,
  queueLit,
  ROWS,
  SPREAD_DEFAULT,
  SPREAD_SETS,
  type SpreadSet,
  use,
} from "../models/spread";
import {
  attr,
  type Controller,
  follow,
  type Host,
  heat,
  seeded,
  stageKit,
  type Track,
} from "./core";
import { modeControl } from "./kit4";

const SPEED = 80;
const EVERY = 0.22;
/** Queue segments light or clear at this rate, per second. */
const FILL = 6;
const FLASH = 0.3;
const SEGMENTS = 8;

interface Mark {
  /** Place index, -1 for an answer from a local copy, -2 for the rows layout. */
  to: number;
  leg: 0 | 1 | 2;
  s: number;
  tone: string;
  /** Seconds a failed mark stays where it stopped. */
  dwell: number;
}

/**
 * Requests leave the client; the router sends each to a place in proportion to the mode's
 * loads (a local copy answers some at the router). A place over its limit heats and its
 * queue strip fills; a place that is down stops its requests in the fail tone. In the rows
 * layout each write lights the row it lands on. A tap or the keys change the mode.
 */
export default function spreadLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ref = readSet(host.svg, SPREAD_SETS, SPREAD_DEFAULT);
  const set = SPREAD_SETS[ref.id] as SpreadSet;
  const rows = set.layout === "rows";
  const n = rows ? 0 : (set.modes[0]?.loads.length ?? 0);
  const places = Array.from({ length: n }, (_, i) =>
    host.find<SVGGElement>(`[data-k="place-${i}"]`),
  );
  const strips = Array.from({ length: n }, (_, i) => host.all<SVGPathElement>(`[data-q="p${i}"]`));
  const db = host.find<SVGGElement>('[data-k="db"]');
  const dbStrip = host.all<SVGPathElement>('[data-q="db"]');
  const cells = Array.from({ length: ROWS }, (_, i) =>
    host.find<SVGPathElement>(`[data-rc="${i}"]`),
  );
  const locals = host.all<SVGPathElement>("[data-local]");
  const x0 = L.entry.x + L.entry.w + 3.2;
  const trunk = kit.track([
    [x0, L.lane],
    [rows ? L.db.x - 3.2 : L.router.x - 3.2, L.lane],
  ]);
  const branches: Track[] = Array.from({ length: n }, (_, i) => kit.track(placeRoute(i, n)));
  const random = seeded(13);
  let reduced = host.reduced();
  let mode = ref.mode;
  const now = () =>
    set.modes[mode] ?? (set.modes[set.modes.length - 1] as SpreadSet["modes"][number]);
  const warm = rows ? [0] : places.map(() => 0);
  const lit = rows ? [0] : places.map(() => 0);
  const flashes = cells.map(() => 0);
  let marks: Mark[] = [];
  let next = 0;

  const targets = () => {
    const m = now();
    if (rows) {
      const busiest = Math.max(...m.loads);
      return { heats: [use(set, busiest)], queues: [queueLit(use(set, busiest), SEGMENTS)] };
    }
    return {
      heats: m.loads.map((load, i) => (m.down?.includes(i) ? 0 : use(set, load, i))),
      queues: m.loads.map((load, i) =>
        m.down?.includes(i) ? 0 : queueLit(use(set, load, i), SEGMENTS),
      ),
    };
  };
  const settle = () => {
    const t = targets();
    t.heats.forEach((value, i) => {
      warm[i] = Math.min(1, value);
    });
    t.queues.forEach((value, i) => {
      lit[i] = value;
    });
  };
  settle();

  const control = modeControl(
    host,
    set.modes.length,
    mode,
    (value) => {
      mode = value;
      if (reduced) settle();
    },
    (value) => kit.word(`m${value}`),
  );

  const pick = (): number => {
    const m = now();
    if (rows) {
      const busiest = m.loads.indexOf(Math.max(...m.loads));
      return m.loads.filter((load) => load > 0).length > 1 ? Math.floor(random() * ROWS) : busiest;
    }
    if (m.local && random() < m.local) return -1;
    const total = m.loads.reduce((sum, load) => sum + load, 0) || 1;
    let roll = random() * total;
    for (let i = 0; i < m.loads.length; i++) {
      roll -= m.loads[i] ?? 0;
      if (roll <= 0) return i;
    }
    return m.loads.length - 1;
  };

  const track = (mark: Mark): Track | undefined =>
    mark.leg === 0 ? trunk : mark.to >= 0 && !rows ? branches[mark.to] : undefined;

  const step = (dt: number) => {
    next -= dt;
    if (next <= 0) {
      next += EVERY * (0.7 + random() * 0.6);
      marks.push({ to: pick(), leg: 0, s: 0, tone: "", dwell: 0 });
    }
    marks = marks.filter((mark) => {
      if (mark.dwell > 0) {
        mark.dwell -= dt;
        return mark.dwell > 0;
      }
      const path = track(mark);
      if (!path) return false;
      mark.s += (SPEED * dt) / Math.max(1, path.length);
      if (mark.s < 1) return true;
      if (mark.leg === 0 && !rows && mark.to >= 0) {
        mark.leg = 1;
        mark.s = 0;
        return true;
      }
      // At the end: a row lights, a down place stops the request, a local copy answers.
      if (rows) flashes[mark.to] = FLASH;
      else if (mark.to >= 0 && now().down?.includes(mark.to)) {
        mark.s = 1;
        mark.tone = "fail";
        mark.dwell = 0.5;
        return true;
      }
      return false;
    });
  };

  return {
    tick(dt) {
      let settling = false;
      const t = targets();
      t.heats.forEach((value, i) => {
        const target = Math.min(1, value);
        warm[i] = reduced ? target : follow(warm[i] ?? 0, target, dt, 0.5);
        if (warm[i] !== target) settling = true;
      });
      t.queues.forEach((value, i) => {
        const from = lit[i] ?? 0;
        lit[i] = reduced
          ? value
          : from + Math.sign(value - from) * Math.min(Math.abs(value - from), dt * FILL);
        if (lit[i] !== value) settling = true;
      });
      const m = now();
      if (rows) {
        heat(db, warm[0] ?? 0);
        const on = Math.round(lit[0] ?? 0);
        dbStrip.forEach((seg, k) => {
          attr(seg, "data-on", k < on ? "" : null);
        });
        cells.forEach((cell, i) => {
          flashes[i] = Math.max(0, (flashes[i] ?? 0) - dt);
          attr(cell, "data-hot", use(set, m.loads[i] ?? 0) > 1 ? "" : null);
          attr(cell, "data-on", !reduced && (flashes[i] ?? 0) > 0 ? "" : null);
        });
      } else {
        places.forEach((part, i) => {
          const down = m.down?.includes(i) ?? false;
          attr(part, "data-state", down ? "failed" : null);
          heat(part, warm[i] ?? 0);
          const on = Math.round(lit[i] ?? 0);
          (strips[i] ?? []).forEach((seg, k) => {
            attr(seg, "data-on", k < on ? "" : null);
          });
        });
        for (const cell of locals) attr(cell, "data-on", m.local ? "" : null);
      }
      host.say(fill(kit.template, set.values(mode, host.locale, kit.word)));
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      step(dt);
      pool.begin();
      for (const mark of marks) {
        const path = track(mark);
        if (!path) continue;
        const [x, y, a] = path.at(mark.s);
        pool.draw(x, y, a, false, mark.tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        marks = [];
        settle();
      }
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
