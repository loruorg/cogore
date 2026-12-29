import { TOP } from "../figures/layouts";
import {
  cellTone,
  checkAt,
  DETECT_DEFAULT,
  DETECT_SETS,
  type DetectSet,
  detectLanes,
  detectValues,
  ENTRIES,
  hasChecks,
  DETECT_LAYOUT as L,
  type Posture,
  postureAt,
} from "../models/detect";
import { fill } from "../models/format";
import { readSet } from "../models/sets";
import {
  attr,
  type Controller,
  clamp,
  control,
  type Host,
  landing,
  seeded,
  stageKit,
  type Track,
} from "./core";
import { modeKeys } from "./kit4";

const SPEED = 80;
const EVERY = 0.28;
/** Seconds per ruler cell while the playhead runs, and the hold at the end of a run. */
const CELL = 0.2;
const HOLD = 1.6;
/** The same time as --dur-crack. */
const CRACK = 0.16;
const LAND = 0.4;
/** The last plan units of a request that reaches a stopped target turn the fail tone. */
const FAIL_TAIL = 24;

type Leg = "in" | "out" | "up" | "upBack" | "down" | "downBack";
const LEGS: readonly Leg[] = ["in", "out", "up", "upBack", "down", "downBack"];

interface Mark {
  leg: Leg;
  s: number;
  tone: string;
}

/**
 * A playhead runs along the ruler and the parts follow its time: at the fault the primary
 * cracks and its lamp goes dark; requests that reach it fail. Gold check pads that fail turn
 * gray, and after the last one the router lights the route to the backup. For a cache set,
 * the cache answers with stale copies, or reads fail. A tap switches the mode: the run
 * starts again and the playhead writes the new time line over the old one.
 */
export default function detectLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ref = readSet(host.svg, DETECT_SETS, DETECT_DEFAULT);
  const set = DETECT_SETS[ref.id] as DetectSet;
  const switching = set.plan === "switch";
  const cells = Array.from({ length: set.cells }, (_, i) => host.find(`[data-tc="${i}"]`));
  const checks = hasChecks(set)
    ? Array.from({ length: set.cells }, (_, i) => host.find(`[data-ck="${i}"]`))
    : [];
  const entries = Array.from({ length: ENTRIES }, (_, k) => host.find(`[data-e="${k}"]`));
  const primary = host.find('[data-k="primary"]');
  const crack = host.find('[data-k="crack"]');
  const lamp = host.find('[data-k="plamp"]');
  const routes = { up: host.find('[data-route="up"]'), down: host.find('[data-route="down"]') };
  const pads = { up: host.find('[data-r="up"]'), down: host.find('[data-r="down"]') };
  const cachePart = host.find<SVGGElement>('[data-k="cache"]');
  const lanes = detectLanes(set);
  const tracks: Partial<Record<Leg, Track>> = {};
  for (const leg of LEGS) if (lanes[leg].length) tracks[leg] = kit.track(lanes[leg]);
  const { ruler } = L;
  const cursor = kit.track([
    [ruler.x, ruler.y + ruler.d / 2],
    [ruler.x + ruler.w, ruler.y + ruler.d / 2],
  ]);
  /** Screen angle of the plan y axis: the cursor crosses the ruler along it. */
  const across = kit
    .track([
      [0, 0],
      [0, 10],
    ])
    .at(0)[2];
  const random = seeded(17);
  let reduced = host.reduced();
  let mode = ref.mode;
  /** Playhead in cells. At the end of the ruler it holds, then the run starts again. */
  let head = set.still + 0.5;
  let hold = 0;
  /** The last cell the playhead wrote in this run. */
  let written = Math.floor(head);
  let crackAt = postureAt(set, mode, set.still).down ? 1 : 0;
  let placed = set.modes[mode]?.cache ? 1 : 0;
  let marks: Mark[] = [];
  let next = 0;

  const writeCell = (i: number) => {
    const tone = cellTone(set, mode, i);
    const cell = cells[i];
    attr(cell, "data-hot", tone === "hot" ? "" : null);
    attr(cell, "data-part", tone === "part" ? "" : null);
    attr(cell, "data-stale", tone === "stale" ? "" : null);
    const check = checks[i];
    if (!check) return;
    const state = checkAt(set, mode, i);
    attr(check, "data-on", state === "check" ? "" : null);
    attr(check, "data-fail", state === "failed" ? "" : null);
  };

  const pose = (p: Posture) => {
    attr(primary, "data-state", p.down ? "failed" : null);
    attr(lamp, "data-state", p.down ? "off" : null);
    for (const name of ["up", "down"] as const) {
      const on =
        p.route === "split" || p.route === (name === "up" ? "primary" : "backup") ? "" : null;
      attr(routes[name], "data-on", on);
      attr(pads[name], "data-on", on);
    }
    p.entries.forEach((tone, k) => {
      attr(entries[k], "data-on", tone === "on" ? "" : null);
      attr(entries[k], "data-stale", tone === "stale" ? "" : null);
      attr(entries[k], "data-hot", tone === "hot" ? "" : null);
    });
  };

  const switchTo = (value: number) => {
    if (value === mode) return;
    mode = value;
    // A new run: the playhead writes the new time line from the start.
    head = reduced ? set.still + 0.5 : 0;
    hold = 0;
    written = reduced ? set.cells - 1 : -1;
    marks = [];
    if (reduced) for (let i = 0; i < set.cells; i++) writeCell(i);
    // The new run is not yet recorded: the cells go quiet until the playhead writes them.
    else
      for (let i = 0; i < set.cells; i++) {
        for (const name of ["data-hot", "data-part", "data-stale"]) attr(cells[i], name, null);
        attr(checks[i], "data-on", null);
        attr(checks[i], "data-fail", null);
      }
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      const value = modeKeys(event.key, mode, set.modes.length);
      if (value === null) return false;
      switchTo(value);
      return true;
    },
    () => switchTo((mode + 1) % set.modes.length),
  );

  /** Where a request goes when it reaches the router or the cache. */
  const route = (p: Posture): Mark => {
    const m = set.modes[mode] ?? set.modes[1];
    if (switching) {
      const to = p.route === "split" ? (random() < m.share ? "primary" : "backup") : p.route;
      return { leg: to === "primary" ? "up" : "down", s: 0, tone: "" };
    }
    if (placed < 1 || !m.cache) return { leg: "up", s: 0, tone: "" };
    if (!p.down)
      return random() < 0.5 ? { leg: "out", s: 0, tone: "" } : { leg: "up", s: 0, tone: "" };
    if (m.tone === "stale") return { leg: "out", s: 0, tone: "stale" };
    if (m.tone === "part" && random() >= m.share) return { leg: "out", s: 0, tone: "" };
    return { leg: "up", s: 0, tone: "" };
  };

  const step = (dt: number, p: Posture) => {
    next -= dt;
    if (next <= 0) {
      next += EVERY * (0.7 + random() * 0.6);
      marks.push({ leg: "in", s: 0, tone: "" });
    }
    const out: Mark[] = [];
    for (const mark of marks) {
      const track = tracks[mark.leg];
      if (!track) continue;
      mark.s += (SPEED * dt) / Math.max(1, track.length);
      if (mark.s < 1) {
        out.push(mark);
        continue;
      }
      if (mark.leg === "in") out.push(route(p));
      else if (mark.leg === "up") {
        // A request that reaches a stopped target fails there.
        if (!p.down) out.push({ leg: "upBack", s: 0, tone: "" });
      } else if (mark.leg === "down") out.push({ leg: "downBack", s: 0, tone: "" });
      else if (mark.leg === "upBack" || mark.leg === "downBack")
        out.push({ leg: "out", s: 0, tone: "" });
    }
    marks = out;
  };

  return {
    tick(dt) {
      const m = set.modes[mode] ?? set.modes[1];
      attr(host.stage, "aria-checked", String(mode === set.modes.length - 1));
      host.say(fill(kit.template, detectValues(ref.id, mode, host.locale, kit.word)));
      if (!reduced) {
        if (head < set.cells) head = Math.min(set.cells, head + dt / CELL);
        else {
          hold += dt;
          if (hold >= HOLD) {
            head = 0;
            hold = 0;
            written = -1;
          }
        }
      }
      const c = Math.min(set.cells - 1, Math.floor(head));
      while (written < c) writeCell(++written);
      const p = postureAt(set, mode, reduced ? set.still : c);
      pose(p);
      crackAt = reduced ? Number(p.down) : clamp(crackAt + (p.down ? 1 : -1) * (dt / CRACK));
      attr(crack, "stroke-dasharray", crackAt >= 1 ? null : `${crackAt.toFixed(3)} 1`);
      const target = m.cache ? 1 : 0;
      placed = reduced ? target : clamp(placed + Math.sign(target - placed) * (dt / LAND));
      if (cachePart) landing(host.cam, cachePart, placed);
      const pool = kit.pool(reduced, 40);
      if (!pool) return false;
      step(dt, p);
      pool.begin();
      for (const mark of marks) {
        const track = tracks[mark.leg];
        if (!track) continue;
        const [x, y, a] = track.at(mark.s);
        const back = mark.leg === "out" || mark.leg === "upBack" || mark.leg === "downBack";
        const failing = mark.leg === "up" && p.down && (1 - mark.s) * track.length < FAIL_TAIL;
        pool.draw(x, y, a, back, failing ? "fail" : mark.tone);
      }
      const [x, y] = cursor.at(clamp(head / set.cells));
      pool.draw(x, y, across, false, "cur", 1.7);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      marks = [];
      if (reduced) {
        head = set.still + 0.5;
        hold = 0;
        written = set.cells - 1;
        for (let i = 0; i < set.cells; i++) writeCell(i);
      }
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-checked");
      kit.restore();
    },
  };
}
