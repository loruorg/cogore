import { TOP } from "../figures/layouts";
import {
  APPROVAL,
  approval,
  approvalRoutes,
  backlog,
  APPROVAL_LAYOUT as L,
} from "../models/approval";
import { fill, num } from "../models/format";
import { attr, type Controller, control, flag, type Host, landing, Runs, stageKit } from "./core";

const SPEED = 100;
/** Screen seconds between two refunds, and between two safe updates. */
const REFUND = 1.1;
const SAFE = 1.7;
/** Seconds a job runs on its workers once it may run. */
const RUN = 0.9;
const LAND = 0.4;
const LAMP = 0.35;

/**
 * One queue: each refund takes a worker half and asks the lock; the person approves one now
 * and then and that half frees for the next refund. Almost all workers wait, so a safe update
 * finds no room and turns back. With the approval queue, refunds wait there, the workers stay
 * free, and safe updates run. A tap, Space or Enter turns the approval queue on or off.
 */
export default function approvalLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const halves = Array.from({ length: APPROVAL.halves }, (_, h) =>
    host.find<SVGPathElement>(`[data-wk="${h}"]`),
  );
  const jobs = Array.from({ length: L.queue.cells }, (_, k) =>
    host.find<SVGPathElement>(`[data-jq="${k}"]`),
  );
  const cells = Array.from({ length: APPROVAL.halves }, (_, k) =>
    host.find<SVGPathElement>(`[data-aq="${k}"]`),
  );
  const gate = host.find<SVGGElement>('[data-k="gate"]');
  const lamp = host.find<SVGPathElement>('[data-k="lock"] [data-lamp]');
  const r = approvalRoutes();
  const toWorkers = kit.track(r.toWorkers);
  const toLock = kit.track(r.toLock);
  const toGate = kit.track(r.toGate);
  const gateToLock = kit.track(r.gateToLock);
  let reduced = host.reduced();
  let separate: boolean = APPROVAL.start;
  let placed = separate ? 1 : 0;
  const busy = new Array<number>(APPROVAL.halves).fill(0);
  /** The half that frees next on one queue: -1 when none is free. */
  let freeing = -1;
  let turn = 0;
  let refund = 0;
  let safe = SAFE / 2;
  let jobsLit = backlog(approval(separate).safeRuns);
  let lampOn = 0;
  const runs = new Runs();

  const still = () => {
    runs.clear();
    busy.fill(0);
    freeing = -1;
    lampOn = 0;
    jobsLit = backlog(approval(separate).safeRuns);
  };
  const toggle = () => {
    separate = !separate;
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
  /** Safe updates run on the first halves that no refund holds. */
  const runSafe = (model: ReturnType<typeof approval>) => {
    for (let n = 0; n < model.safeHalves; n++) busy[model.heldHalves + n] = RUN;
  };

  const oneQueue = (model: ReturnType<typeof approval>) => {
    if (refund > 0) return;
    refund += REFUND;
    // The person approves the refund on half k: it frees, and the next refund takes it.
    const k = turn++ % model.heldHalves;
    lampOn = LAMP;
    runs.add({
      track: toLock,
      s: 0,
      back: true,
      speed: SPEED,
      done: () => {
        freeing = k;
        runs.add({
          track: toWorkers,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            freeing = -1;
            runs.add({ track: toLock, s: 0, back: false, speed: SPEED, tone: "slow" });
          },
        });
      },
    });
  };
  const approvalQueue = () => {
    if (refund > 0) return;
    refund += REFUND;
    runs.add({ track: toGate, s: 0, back: false, speed: SPEED });
    runs.add({
      track: gateToLock,
      s: 0,
      back: false,
      speed: SPEED,
      done: () => {
        lampOn = LAMP;
        // Approved: the refund runs on one worker half for a moment.
        runs.add({
          track: toLock,
          s: 0,
          back: true,
          speed: SPEED,
          done: () => {
            busy[APPROVAL.halves - 1] = RUN;
          },
        });
      },
    });
  };

  return {
    tick(dt) {
      const model = approval(separate);
      host.say(
        fill(kit.template, {
          mode: kit.word(model.mode),
          held: num(model.held, host.locale),
          total: num(APPROVAL.workers, host.locale),
          verdict: kit.word(model.verdict),
        }),
      );
      attr(host.stage, "aria-checked", String(separate));
      const target = separate ? 1 : 0;
      placed = reduced
        ? target
        : Math.min(1, Math.max(0, placed + Math.sign(target - placed) * (dt / LAND)));
      if (gate) landing(host.cam, gate, placed);
      const pool = kit.pool(reduced, 24);
      if (pool) {
        refund -= dt;
        safe -= dt;
        lampOn = Math.max(0, lampOn - dt);
        for (let h = 0; h < busy.length; h++) busy[h] = Math.max(0, (busy[h] as number) - dt);
        if (separate) approvalQueue();
        else oneQueue(model);
        if (safe <= 0) {
          safe += SAFE;
          runs.add({
            track: toWorkers,
            s: 0,
            back: false,
            speed: SPEED,
            done: () => {
              if (separate) {
                runSafe(model);
                jobsLit = Math.max(0, jobsLit - 1);
              } else {
                // No room: the safe update turns back and waits in the job queue.
                jobsLit = Math.min(backlog(false), jobsLit + 1);
                runs.add({ track: toWorkers, s: 0, back: true, speed: SPEED, tone: "retry" });
              }
            },
          });
        }
        runs.step(dt);
      } else if (separate) runSafe(model);
      halves.forEach((half, h) => {
        const held = h < model.heldHalves && h !== freeing;
        attr(half, "data-held", held ? "" : null);
        flag(half, !held && (busy[h] as number) > 0);
      });
      jobs.forEach((cell, k) => {
        flag(cell, k < jobsLit);
      });
      cells.forEach((cell, k) => {
        flag(cell, k < model.queuedCells);
      });
      attr(lamp, "data-state", lampOn > 0 ? null : "idle");
      if (!pool) return placed !== target;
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
