import { TOP } from "../figures/layouts";
import { fill, num, span } from "../models/format";
import { backupPads, lastBackup, RESTORE, restore, restoreLanes } from "../models/restore";
import { attr, type Controller, control, flag, type Host, Runs, stageKit } from "./core";

const SPEED = 90;
/** Screen seconds per minute on the ruler, and per real second of restore. */
const MINUTE = 0.1;
const RESTORE_SCREEN = 1 / 8000;
const HOLD = 1.6;
const CRACK = 0.16;

type Phase = "run" | "restore" | "hold";

/**
 * One hour of writes runs along the ruler. At each backup the minutes since the last one turn
 * copper and a copy goes to the vault. At minute 59 the data is lost: the database cracks,
 * and the minutes since the last backup turn hot. Then the copy comes back through the
 * restore lane; the bar fills over the restore time. Arrow keys change the backup interval;
 * a tap changes the restore rate.
 */
export default function restoreLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const minutes = Array.from({ length: RESTORE.minutes }, (_, m) =>
    host.find<SVGPathElement>(`[data-mn="${m}"]`),
  );
  const pads = backupPads().map((m) => [m, host.find<SVGPathElement>(`[data-bk="${m}"]`)] as const);
  const bar = Array.from({ length: RESTORE.cells }, (_, i) =>
    host.find<SVGPathElement>(`[data-bar="${i}"]`),
  );
  const vault = Array.from({ length: RESTORE.cells }, (_, i) =>
    host.find<SVGPathElement>(`[data-vault="${i}"]`),
  );
  const db = host.find<SVGGElement>('[data-k="db"]');
  const crack = db?.querySelector<SVGPathElement>('[data-k="crack"]') ?? null;
  const lanes = restoreLanes();
  const backupLane = kit.track(lanes.backup);
  const restoreLane = kit.track(lanes.restore);
  let reduced = host.reduced();
  let index: number = RESTORE.start;
  let fast: boolean = RESTORE.fast;
  let phase: Phase = "hold";
  let clock = 0;
  let minute: number = RESTORE.lossMinute;
  let progress = 1;
  let crackAt = 1;
  let stored = 6;
  let next = 0;
  /** Minute states: 0 not yet, 1 written, 2 backed up, 3 lost. */
  const state: number[] = [];
  const runs = new Runs();

  const end = () => {
    const interval = RESTORE.intervals[index] ?? 60;
    const last = lastBackup(interval);
    for (let m = 0; m < RESTORE.minutes; m++)
      state[m] = m >= last && m <= RESTORE.lossMinute ? 3 : 2;
    phase = "hold";
    clock = 0;
    progress = 1;
    crackAt = 1;
    runs.clear();
  };
  end();

  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        fast = !fast;
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      index = Math.min(RESTORE.intervals.length - 1, Math.max(0, index + delta));
      if (reduced) end();
      return true;
    },
    () => {
      fast = !fast;
    },
  );

  return {
    tick(dt) {
      attr(host.stage, "aria-pressed", String(fast));
      const model = restore(index, fast);
      const interval = RESTORE.intervals[index] ?? 60;
      host.say(
        fill(kit.template, {
          interval: span(model.intervalS, host.locale),
          rpo: span(model.rpoS, host.locale),
          rto: span(model.rtoS, host.locale),
          rate: num(model.rate, host.locale),
        }),
      );
      if (reduced) end();
      minutes.forEach((cell, m) => {
        const value = state[m] ?? 0;
        attr(cell, "data-wait", value === 1 ? "" : null);
        attr(cell, "data-on", value === 2 ? "" : null);
        attr(cell, "data-bad", value === 3 ? "" : null);
      });
      for (const [m, pad] of pads) flag(pad, m % interval === 0);
      const lit = Math.floor(progress * RESTORE.cells + 1e-6);
      bar.forEach((cell, i) => {
        flag(cell, i < lit);
      });
      vault.forEach((cell, i) => {
        flag(cell, i < stored);
      });
      const broken = phase === "restore";
      attr(db, "data-state", broken ? "failed" : null);
      attr(crack, "stroke-dasharray", broken ? `${Math.min(1, crackAt).toFixed(3)} 1` : "0 1");
      const pool = kit.pool(reduced, 32);
      if (!pool) return false;
      clock += dt;
      if (phase === "run") {
        const before = minute;
        minute = Math.min(RESTORE.lossMinute, minute + dt / MINUTE);
        for (let m = Math.floor(before); m < Math.floor(minute); m++) {
          state[m] = 1;
          const done = m + 1;
          if (done % interval === 0) {
            for (let k = 0; k < done; k++) if (state[k] === 1) state[k] = 2;
            stored = (stored % RESTORE.cells) + 1;
            runs.add({ track: backupLane, s: 0, back: false, speed: SPEED });
          }
        }
        if (minute >= RESTORE.lossMinute) {
          state[RESTORE.lossMinute] = 1;
          for (let m = 0; m < RESTORE.minutes; m++) if (state[m] === 1) state[m] = 3;
          phase = "restore";
          progress = 0;
          crackAt = 0;
          clock = 0;
        }
      } else if (phase === "restore") {
        crackAt += dt / CRACK;
        progress = Math.min(1, progress + dt / Math.max(0.2, model.rtoS * RESTORE_SCREEN));
        next -= dt;
        if (next <= 0) {
          next = fast ? 0.07 : 0.35;
          runs.add({ track: restoreLane, s: 0, back: false, speed: SPEED });
        }
        if (progress >= 1) {
          phase = "hold";
          clock = 0;
        }
      } else if (clock >= HOLD) {
        state.fill(0);
        minute = 0;
        phase = "run";
        clock = 0;
      }
      runs.step(dt);
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) end();
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
