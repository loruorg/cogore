import { TOP } from "../figures/layouts";
import {
  DONE,
  DRAIN_DEFAULT,
  DRAIN_SETS,
  type DrainFrame,
  type DrainSet,
  drainLanes,
  drainValues,
  DRAIN_LAYOUT as L,
  QUEUE,
  SIDE,
} from "../models/drain";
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
/** Seconds one run of the ruler takes, and the hold at its end. */
const RUN = 7.5;
const HOLD = 1.4;
const LAND = 0.4;

interface Mark {
  track: Track;
  s: number;
  back: boolean;
  tone: string;
  after?: () => void;
}

const TONES = ["data-on", "data-hot", "data-bad", "data-lease"] as const;
const paint = (element: Element | null, value: string) => {
  for (const name of TONES) attr(element, name, name === `data-${value}` ? "" : null);
};

/**
 * Jobs run from the producer into the queue, from the head to the workers, and on to the
 * done store. A playhead records the run on the ruler, and the parts follow its time: the
 * backlog drains, a job that always fails goes back to the head (or to the side queue), a
 * lease ends and a second worker runs the same job. For a bounded queue, jobs that find it
 * full turn back at once. A tap switches the mode, and a new run starts.
 */
export default function drainLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ref = readSet(host.svg, DRAIN_SETS, DRAIN_DEFAULT);
  const set = DRAIN_SETS[ref.id] as DrainSet;
  const timed = set.flow !== "bound";
  const cellTime = RUN / set.ruler.cells;
  const ruler = Array.from({ length: set.ruler.rows }, (_, r) =>
    Array.from({ length: set.ruler.cells }, (_, i) => host.find(`[data-rc="${r}-${i}"]`)),
  );
  const pads = Array.from({ length: set.ruler.cells }, (_, i) => host.find(`[data-ck="${i}"]`));
  const queue = Array.from({ length: QUEUE }, (_, k) => host.find(`[data-q="${k}"]`));
  const done = Array.from({ length: DONE }, (_, i) => host.find(`[data-d="${i}"]`));
  const side = Array.from({ length: SIDE }, (_, i) => host.find(`[data-s="${i}"]`));
  const jobs = [host.find('[data-w="0"]'), host.find('[data-w="1"]')];
  const second = host.find<SVGGElement>('[data-k="worker-1"]');
  const sidePart = host.find<SVGGElement>('[data-k="side"]');
  const lanes = drainLanes(set);
  const tracks = {
    in: kit.track(lanes.in),
    back: kit.track(lanes.back),
    side: kit.track(lanes.side),
    work: lanes.work.map((w) => ({
      to: kit.track(w.to),
      back: kit.track(w.back),
      done: kit.track(w.done),
    })),
  };
  const cursor = kit.track([
    [L.ruler.x, L.ruler.y + L.ruler.d / 2],
    [L.ruler.x + L.ruler.w, L.ruler.y + L.ruler.d / 2],
  ]);
  const across = kit
    .track([
      [0, 0],
      [0, 10],
    ])
    .at(0)[2];
  const random = seeded(23);
  let reduced = host.reduced();
  let mode = ref.mode;
  let head = set.still + 0.5;
  let hold = 0;
  let written = set.ruler.cells - 1;
  let last = Math.floor(head);
  let landed = [1, set.modes[mode]?.workers === 2 ? 1 : 0];
  let sideAt = set.modes[mode]?.side ? 1 : 0;
  let marks: Mark[] = [];
  let arrive = 0;
  const serve = [0, 0];
  /** Bounded queue: free places in the buffer (the queue is full at the start). */
  let room = 0;

  const writeCell = (i: number) => {
    const rows = set.rows(mode);
    ruler.forEach((row, r) => {
      paint(row[i] ?? null, rows[r]?.[i] ?? "");
    });
    const pad = set.pads(mode)[i] ?? "";
    attr(pads[i] ?? null, "data-on", pad === "on" ? "" : null);
    attr(pads[i] ?? null, "data-fail", pad === "fail" ? "" : null);
  };
  const pose = (frame: DrainFrame) => {
    frame.queue.forEach((value, k) => {
      paint(queue[k] ?? null, value);
    });
    frame.done.forEach((value, i) => {
      paint(done[i] ?? null, value);
    });
    frame.side.forEach((value, i) => {
      paint(side[i] ?? null, value);
    });
    frame.workers.forEach((value, k) => {
      paint(jobs[k] ?? null, value);
    });
  };
  const restart = () => {
    head = 0;
    hold = 0;
    written = -1;
    last = -1;
  };

  const switchTo = (value: number) => {
    if (value === mode) return;
    mode = value;
    marks = [];
    room = 0;
    if (reduced) {
      head = set.still + 0.5;
      written = set.ruler.cells - 1;
      for (let i = 0; i < set.ruler.cells; i++) writeCell(i);
      return;
    }
    if (!timed) {
      for (let i = 0; i < set.ruler.cells; i++) writeCell(i);
      return;
    }
    restart();
    // The new run is not yet recorded: the ruler goes quiet until the playhead writes it.
    for (const row of ruler) for (const cell of row) paint(cell, "");
    for (const pad of pads) {
      attr(pad, "data-on", null);
      attr(pad, "data-fail", null);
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

  const send = (track: Track | undefined, tone = "", back = false, after?: () => void) => {
    if (track) marks.push({ track, s: 0, back, tone, ...(after ? { after } : {}) });
  };
  /** A job from the head to worker k, then on to the done store. */
  const work = (k: number, tone = "") => {
    const lane = tracks.work[k];
    if (lane) send(lane.to, tone, false, () => send(lane.done, tone));
  };

  /** Marks that a new ruler cell starts (the timed flows). */
  const onCell = (c: number) => {
    const rows = set.rows(mode);
    if (set.flow === "poison") {
      const lane = tracks.work[0];
      if (rows[0]?.[c] === "hot")
        // A failed try: the job goes back to the head of the queue.
        send(lane?.to, "", false, () => send(lane?.back, "fail", true));
      else work(0);
      const limit = rows[0]?.findIndex((v) => v !== "hot") ?? -1;
      if (c === limit) send(tracks.side, "fail");
    } else if (set.flow === "lease") {
      const pad = set.pads(mode)[c];
      if (c === 0) send(tracks.work[0]?.to);
      if (mode === 0 && pad === "fail") send(tracks.work[1]?.to, "slow");
      if (mode === 1 && pad === "on" && c > 0) send(tracks.work[0]?.back, "beat", true);
      if (c === set.ruler.cells - 1) {
        send(tracks.work[0]?.done);
        if (mode === 0) send(tracks.work[1]?.done, "slow");
      }
    }
  };

  const step = (dt: number, frame: DrainFrame) => {
    if (set.flow === "drain" || set.flow === "bound") {
      arrive -= dt;
      if (arrive <= 0) {
        arrive += (set.flow === "bound" ? 0.2 : 0.9) * (0.7 + random() * 0.6);
        const full = set.flow === "bound" && mode === 1 && room <= 0;
        if (full)
          // The buffer is full: the job turns back at once.
          send(tracks.in, "", false, () => send(tracks.back, "fail", true));
        else {
          if (set.flow === "bound" && mode === 1) room -= 1;
          send(tracks.in);
        }
      }
      frame.workers.forEach((value, k) => {
        if (value !== "on" || (landed[k] ?? 0) < 1) return;
        serve[k] = (serve[k] ?? 0) - dt;
        if ((serve[k] ?? 0) > 0) return;
        // The service of a bounded queue finishes 2.3 jobs/s.
        serve[k] = (serve[k] ?? 0) + (set.flow === "bound" ? 1 / 2.3 : 0.24);
        if (set.flow === "bound") room = Math.min(1, room + 1);
        work(k);
      });
    }
    const out: Mark[] = [];
    // `after` adds the next leg to this list, so the loop moves it on in the same frame.
    for (const mark of marks) {
      mark.s += (SPEED * dt) / Math.max(1, mark.track.length);
      if (mark.s < 1) out.push(mark);
      else mark.after?.();
    }
    marks = out.slice(-36);
  };

  return {
    tick(dt) {
      const m = set.modes[mode] ?? set.modes[1];
      attr(host.stage, "aria-checked", String(mode === set.modes.length - 1));
      host.say(fill(kit.template, drainValues(ref.id, mode, host.locale, kit.word)));
      if (!reduced && timed) {
        if (head < set.ruler.cells) head = Math.min(set.ruler.cells, head + dt / cellTime);
        else {
          hold += dt;
          if (hold >= HOLD) restart();
        }
      }
      const c = Math.min(set.ruler.cells - 1, Math.floor(head));
      while (written < c) writeCell(++written);
      const frame = set.frame(mode, reduced || !timed ? set.still : c);
      pose(frame);
      const targets = [1, m.workers === 2 ? 1 : 0];
      landed = landed.map((value, k) => {
        const target = targets[k] ?? 0;
        return reduced ? target : clamp(value + Math.sign(target - value) * (dt / LAND));
      });
      if (second) landing(host.cam, second, landed[1] ?? 0);
      const sideTarget = m.side ? 1 : 0;
      sideAt = reduced ? sideTarget : clamp(sideAt + Math.sign(sideTarget - sideAt) * (dt / LAND));
      if (sidePart) landing(host.cam, sidePart, sideAt);
      const pool = kit.pool(reduced, 40);
      if (!pool) return false;
      if (timed && c !== last && head < set.ruler.cells) {
        last = c;
        onCell(c);
      }
      step(dt, frame);
      pool.begin();
      for (const mark of marks) {
        const [x, y, a] = mark.track.at(mark.s);
        pool.draw(x, y, a, mark.back, mark.tone);
      }
      if (timed) {
        const [x, y] = cursor.at(clamp(head / set.ruler.cells));
        pool.draw(x, y, across, false, "cur", 1.7);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      marks = [];
      if (reduced) {
        head = set.still + 0.5;
        hold = 0;
        written = set.ruler.cells - 1;
        for (let i = 0; i < set.ruler.cells; i++) writeCell(i);
      }
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-checked");
      kit.restore();
    },
  };
}
