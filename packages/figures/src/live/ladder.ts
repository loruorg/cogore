import { LADDER } from "../figures/layouts";
import { fill } from "../models/format";
import { type Controller, flag, follow, type Host, slider, stageKit, Track } from "./core";

/** Seconds per decade: every power of ten takes the same beat. */
const BEAT = 0.6;
const REST = 1.2;
const RESUME = 8;

/**
 * The numbers page: a mark runs the delay line one decade per beat and lights each step it
 * passes. Arrow keys or a drag pick a step; the mark goes there and waits.
 */
export default function ladderLive(host: Host): Controller {
  const kit = stageKit(host, LADDER.top);
  const pads = host.all<SVGPathElement>("[data-rung]");
  const steps = pads.map((pad) => ({
    log: Math.log10(Number(pad.dataset.ms) || 1),
    name: pad.dataset.name ?? "",
    time: pad.dataset.time ?? "",
  }));
  if (!steps.length) return { tick: () => false };
  const first = Math.floor(Math.min(...steps.map((step) => step.log)));
  const last = Math.ceil(Math.max(...steps.map((step) => step.log)));
  const z = LADDER.top + 0.3;
  const line = new Track(host.cam, [
    [LADDER.x(first, first), LADDER.line, z],
    [LADDER.x(last, first), LADDER.line, z],
  ]);
  let reduced = host.reduced();
  /** Position on the scale, in decades from `first`. */
  let at = last - first;
  let current = steps.length - 1;
  let touring = !reduced;
  let rest = REST;
  let idle = 0;
  let target = at;

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: steps.length - 1,
    step: 1,
    value: current,
    text: (value) => `${steps[value]?.name ?? ""}, ${steps[value]?.time ?? ""}`,
    change: (value) => {
      touring = false;
      idle = 0;
      current = value;
      target = (steps[value]?.log ?? first) - first;
    },
  });

  return {
    tick(dt) {
      if (touring) {
        if (at >= last - first) {
          rest -= dt;
          if (rest <= 0) {
            at = 0;
            rest = REST;
          }
        } else at = Math.min(last - first, at + dt / BEAT);
        // The step just passed is the one the readout names.
        let passed = 0;
        steps.forEach((step, i) => {
          if (step.log - first <= at + 1e-6) passed = i;
        });
        current = passed;
      } else {
        at = reduced ? target : follow(at, target, dt, 0.25);
        idle += dt;
        if (!reduced && idle > RESUME) {
          touring = true;
          at = 0;
        }
      }
      pads.forEach((pad, i) => {
        flag(pad, i === current);
      });
      const step = steps[current];
      host.say(fill(kit.template, { step: step?.name ?? "", time: step?.time ?? "" }));
      const pool = kit.pool(reduced, 4);
      if (!pool) return false;
      pool.begin();
      const [x, y, angle] = line.at(at / (last - first));
      pool.draw(x, y, angle);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) touring = false;
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
