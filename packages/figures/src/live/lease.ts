import { TOP } from "../figures/layouts";
import { fill } from "../models/format";
import { LEASE, lease, leaseRoutes, writeRoutes } from "../models/lease";
import { attr, type Controller, control, flag, type Host, Runs, stageKit } from "./core";

const SPEED = 90;
/** Screen seconds of one lease (30 s), between renewals, of the hold and after a turn. */
const TERM = 3;
const RENEW = 0.8;
const HOLD = 2.4;
const WAKE = 0.9;
const SETTLE = 1.4;

type Phase = "hold" | "pause" | "take" | "late" | "settle";

/**
 * One turn: the holder renews its lease, then pauses; the lease timer runs out; the other
 * runner takes a new lease with the next token and writes. The old holder wakes and writes
 * late with its old token: with fencing the store rejects it, without fencing it takes it and
 * the data has two owners (a hot cell). Then the roles swap. A tap turns fencing on or off.
 */
export default function leaseLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const timer = Array.from({ length: LEASE.timer }, (_, i) =>
    host.find<SVGPathElement>(`[data-tm="${i}"]`),
  );
  const holders = [0, 1].map((r) => host.find<SVGPathElement>(`[data-holder="${r}"]`));
  const tokens = [0, 1].map((r) => host.find<SVGPathElement>(`[data-tok="${r}"]`));
  const runners = [0, 1].map((r) => host.find<SVGGElement>(`[data-k="runner-${r}"]`));
  const lamps = runners.map((part) => part?.querySelector<SVGPathElement>("[data-lamp]") ?? null);
  const cells = Array.from({ length: LEASE.cells }, (_, i) =>
    host.find<SVGPathElement>(`[data-dc="${i}"]`),
  );
  const storeLamp = host.find<SVGPathElement>('[data-k="store"] [data-lamp]');
  const lanes = (r: 0 | 1) => {
    const a = leaseRoutes(r);
    const b = writeRoutes(r);
    return {
      ask: kit.track(a.ask),
      grant: kit.track(a.grant),
      write: kit.track(b.write),
      answer: kit.track(b.answer),
    };
  };
  const tracks = [lanes(0), lanes(1)] as const;
  let reduced = host.reduced();
  let fencing: boolean = LEASE.start;
  let turn = 1;
  let holder: 0 | 1 = 1;
  let phase: Phase = "hold";
  let clock = 0;
  let left = TERM;
  let renew = RENEW / 2;
  let cursor: number = LEASE.written;
  /** Cells: 0 empty, 1 good write, 2 late write that the store took. */
  const data: number[] = cells.map((_, i) => (i < LEASE.written ? 1 : 0));
  /** Token cells: 0 off, 1 holds, 2 old token it still trusts. */
  const tok: number[] = [0, 1];
  const paused = [false, false];
  let last: { old: number; accepted: boolean } = { old: LEASE.firstToken, accepted: false };
  let broken = false;
  const runs = new Runs();

  const still = () => {
    runs.clear();
    turn = 1;
    holder = 1;
    phase = "hold";
    clock = 0;
    left = TERM;
    cursor = LEASE.written;
    data.fill(0);
    for (let i = 0; i < LEASE.written; i++) data[i] = 1;
    if (!fencing) data[LEASE.written] = 2;
    tok[0] = fencing ? 0 : 2;
    tok[1] = 1;
    paused[0] = paused[1] = false;
    broken = !fencing;
    last = { old: LEASE.firstToken, accepted: !fencing };
  };

  const write = (r: 0 | 1, late: boolean) => {
    const t = tracks[r];
    runs.add({
      track: t.write,
      s: 0,
      back: false,
      speed: SPEED,
      tone: late ? "slow" : "",
      done: () => {
        const rejected = late && fencing;
        if (!rejected) {
          if (cursor >= LEASE.cells) {
            data.fill(0);
            cursor = 0;
            broken = false;
          }
          data[cursor] = late ? 2 : 1;
          cursor += 1;
          if (late) broken = true;
        }
        if (late) last = { old: lease(fencing, turn - 1).old, accepted: !rejected };
        runs.add({
          track: t.answer,
          s: 0,
          back: false,
          speed: SPEED,
          tone: rejected ? "fail" : "",
          done: () => {
            if (late) tok[r] = rejected ? 0 : 2;
          },
        });
      },
    });
  };

  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      fencing = !fencing;
      if (reduced) still();
      return true;
    },
    () => {
      fencing = !fencing;
      if (reduced) still();
    },
  );

  return {
    tick(dt) {
      attr(host.stage, "aria-checked", String(fencing));
      host.say(
        fill(kit.template, {
          mode: kit.word(fencing ? "on" : "off"),
          lease: `${LEASE.leaseS} s`,
          old: String(last.old),
          verdict: kit.word(last.accepted ? "accepted" : "rejected"),
        }),
      );
      const lit = Math.ceil((Math.max(0, left) / TERM) * LEASE.timer - 0.01);
      timer.forEach((cell, i) => {
        flag(cell, i < lit);
      });
      holders.forEach((pad, r) => {
        flag(pad, r === holder && left > 0);
      });
      tokens.forEach((cell, r) => {
        attr(cell, "data-on", tok[r] === 1 ? "" : null);
        attr(cell, "data-stale", tok[r] === 2 ? "" : null);
      });
      runners.forEach((part, r) => {
        attr(part, "data-state", paused[r] ? "failed" : null);
        attr(lamps[r] ?? null, "data-state", paused[r] ? "off" : null);
      });
      cells.forEach((cell, i) => {
        attr(cell, "data-on", data[i] === 1 ? "" : null);
        attr(cell, "data-bad", data[i] === 2 ? "" : null);
      });
      attr(storeLamp, "data-state", broken ? "hot" : null);
      const pool = kit.pool(reduced, 24);
      if (!pool) return false;

      const other: 0 | 1 = holder === 0 ? 1 : 0;
      clock += dt;
      left -= dt;
      if (phase !== "pause" && phase !== "take") {
        renew -= dt;
        if (renew <= 0) {
          renew += RENEW;
          const t = tracks[holder];
          runs.add({
            track: t.ask,
            s: 0,
            back: false,
            speed: SPEED,
            done: () =>
              runs.add({
                track: t.grant,
                s: 0,
                back: false,
                speed: SPEED,
                done: () => {
                  left = TERM;
                },
              }),
          });
        }
      }
      if (phase === "hold" && clock >= HOLD) {
        phase = "pause";
        paused[holder] = true;
      } else if (phase === "pause" && left <= 0) {
        phase = "take";
        tok[holder] = 2;
        const t = tracks[other];
        runs.add({
          track: t.ask,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            holder = other;
            left = TERM;
            runs.add({
              track: t.grant,
              s: 0,
              back: false,
              speed: SPEED,
              done: () => {
                tok[other] = 1;
                write(other, false);
                clock = 0;
                phase = "late";
              },
            });
          },
        });
      } else if (phase === "late" && clock >= WAKE) {
        const old: 0 | 1 = holder === 0 ? 1 : 0;
        paused[old] = false;
        turn += 1;
        write(old, true);
        phase = "settle";
        clock = 0;
      } else if (phase === "settle" && clock >= SETTLE) {
        tok[holder === 0 ? 1 : 0] = 0;
        phase = "hold";
        clock = 0;
        renew = RENEW / 2;
      }
      runs.step(dt);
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
