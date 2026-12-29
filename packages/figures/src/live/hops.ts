import { TOP } from "../figures/layouts";
import { fill } from "../models/format";
import { HOPS_DEFAULT, HOPS_SETS, type HopsSet, legRoute, RULER, rulerLit } from "../models/hops";
import { readSet } from "../models/sets";
import { attr, type Controller, type Host, landing, stageKit, type Track } from "./core";
import { modeControl } from "./kit4";

const LAND = 0.4;
/** Seconds the full ruler stays before the request runs again. */
const HOLD = 1.4;

/**
 * One request runs its legs step by step: the legs of a step move together, the next step
 * starts when the slowest leg of this one arrives. The ruler fills with the real time, at
 * one scale for every mode of the set. Setup legs (a handshake) run in the slow tone.
 */
export default function hopsLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ref = readSet(host.svg, HOPS_SETS, HOPS_DEFAULT);
  const set = HOPS_SETS[ref.id] as HopsSet;
  const services = Array.from({ length: set.services }, (_, i) =>
    host.find<SVGGElement>(`[data-k="svc-${i + 1}"]`),
  );
  const links = host.all<SVGPathElement>("[data-svc]");
  const cells = Array.from({ length: RULER }, (_, k) =>
    host.find<SVGPathElement>(`[data-rl="${k}"]`),
  );
  const routes = new Map<string, Track>();
  const route = (from: number, to: number) => {
    const key = `${from}>${to}`;
    let track = routes.get(key);
    if (!track) {
      track = kit.track(legRoute(set, from, to));
      routes.set(key, track);
    }
    return track;
  };
  let reduced = host.reduced();
  let mode = ref.mode;
  const placed: number[] = services.map((_, i) => (i < (set.modes[mode]?.services ?? 0) ? 1 : 0));
  /** Index of the running step, seconds into it, and real ms done before it. */
  let step = 0;
  let into = 0;
  let done = 0;
  let hold = 0;
  const now = () =>
    set.modes[mode] ?? (set.modes[set.modes.length - 1] as HopsSet["modes"][number]);
  const fullMs = () =>
    now().steps.reduce((sum, s) => sum + Math.max(0, ...s.map((leg) => leg.ms)), 0);
  const restart = () => {
    step = 0;
    into = 0;
    done = 0;
    hold = 0;
  };

  const control = modeControl(
    host,
    set.modes.length,
    mode,
    (value) => {
      mode = value;
      restart();
    },
    (value) => kit.word(`m${value}`),
  );

  return {
    tick(dt) {
      let settling = false;
      const m = now();
      services.forEach((part, i) => {
        const target = i < m.services ? 1 : 0;
        const from = placed[i] ?? 0;
        const value = reduced
          ? target
          : Math.min(1, Math.max(0, from + Math.sign(target - from) * (dt / LAND)));
        placed[i] = value;
        if (value !== target) settling = true;
        if (part) landing(host.cam, part, value);
      });
      for (const link of links)
        attr(link, "style", Number(link.dataset.svc) <= m.services ? null : "display:none");
      host.say(fill(kit.template, set.values(mode, host.locale, kit.word)));
      const pool = kit.pool(reduced, 64);
      let shownMs = fullMs();
      if (pool) {
        const legs = m.steps[step];
        pool.begin();
        if (legs) {
          const span = Math.max(0, ...legs.map((leg) => leg.ms));
          into += dt;
          for (const leg of legs) {
            const s = into / Math.max(0.001, leg.ms * set.scale);
            if (s >= 1) continue;
            const [x, y, a] = route(leg.from, leg.to).at(s);
            pool.draw(x, y, a, leg.to < leg.from, leg.setup ? "slow" : "");
          }
          shownMs = done + Math.min(span, into / set.scale);
          if (into >= span * set.scale) {
            done += span;
            step += 1;
            into = 0;
          }
        } else {
          hold += dt;
          if (hold >= HOLD) restart();
        }
        pool.end();
      }
      const lit = rulerLit(set, shownMs);
      cells.forEach((cell, k) => {
        attr(cell, "data-on", k < lit ? "" : null);
      });
      return pool ? true : settling;
    },
    motion(value) {
      reduced = value;
      restart();
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
