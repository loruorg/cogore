import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import {
  barPath,
  type Call,
  RETRY,
  retryCalls,
  retryLoad,
  retryPeak,
  retryRoute,
} from "../models/retries";
import { attr, type Controller, control, type Host, heat, stageKit, type Track } from "./core";

const SPEED = 110;
/** Seconds the full recording stays before the run starts again. */
const HOLD = 2;

interface Trip {
  call: Call;
  s: number;
  back: boolean;
}

/**
 * The retry storm plays in real time: each call is a mark from its client, a retry is a warn
 * mark, a call that fails turns back. The recorder draws the load of each quarter second.
 * Arrow keys change the retries per call; a tap turns jitter on or off.
 */
export default function retriesLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const bars = host.all<SVGPathElement>("[data-bar]");
  const service = host.find<SVGGElement>('[data-k="service"]');
  const crack = service?.querySelector<SVGPathElement>('[data-k="crack"]') ?? null;
  const routes: Track[] = Array.from({ length: RETRY.clients }, (_, i) => kit.track(retryRoute(i)));
  const bins = bars.length;
  let reduced = host.reduced();
  let retries: number = RETRY.start;
  let jitter = false;
  let calls = retryCalls(retries, jitter);
  let load = retryLoad(calls);
  /** Time in the run; past the end, the full recording holds. */
  let t: number = RETRY.horizon;
  let next = calls.length;
  let trips: Trip[] = [];
  const shown = new Array<number>(bins).fill(-1);

  const reset = () => {
    calls = retryCalls(retries, jitter);
    load = retryLoad(calls);
    t = reduced ? RETRY.horizon + HOLD : 0;
    next = reduced ? calls.length : 0;
    trips = [];
  };
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        jitter = !jitter;
        reset();
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      retries = Math.min(RETRY.maxRetries, Math.max(0, retries + delta));
      reset();
      return true;
    },
    () => {
      jitter = !jitter;
      reset();
    },
  );

  return {
    tick(dt) {
      if (!reduced) t += dt;
      if (t > RETRY.horizon + HOLD) {
        t = 0;
        next = 0;
      }
      // Bars: a bin shows the calls made so far in it.
      const counts = new Array<number>(bins).fill(0);
      const normal = (RETRY.clients * RETRY.bin) / RETRY.period;
      for (let i = 0; i < calls.length && (calls[i] as Call).t <= t; i++) {
        const k = Math.floor((calls[i] as Call).t / RETRY.bin);
        if (k < bins) counts[k] = (counts[k] ?? 0) + 1;
      }
      bars.forEach((bar, k) => {
        const value = counts[k] ?? 0;
        if (shown[k] === value) return;
        shown[k] = value;
        attr(bar, "d", barPath(host.cam, k, value / normal));
        attr(bar, "data-hot", value / normal >= 3 ? "" : null);
      });
      const down = t >= RETRY.crashAt && t < RETRY.crashAt + RETRY.downFor;
      attr(service, "data-state", down ? "failed" : null);
      attr(crack, "stroke-dasharray", down ? null : "0 1");
      const now = Math.min(bins - 1, Math.floor(t / RETRY.bin));
      heat(service, down || t > RETRY.horizon ? 0 : Math.min(1, ((load[now] ?? 0) - 1) / 4));
      host.say(
        fill(kit.template, {
          retries: num(retries, host.locale),
          jitter: kit.word(jitter ? "jitter" : "nojitter"),
          peak: num(retryPeak(retries, jitter), host.locale, 1),
        }),
      );
      attr(
        host.stage,
        "aria-description",
        `${num(retries, host.locale)}, ${kit.word(jitter ? "jitter" : "nojitter")}`,
      );
      const pool = kit.pool(reduced, 48);
      if (!pool) return false;
      while (next < calls.length && (calls[next] as Call).t <= t) {
        trips.push({ call: calls[next] as Call, s: 0, back: false });
        next += 1;
      }
      trips = trips.filter((trip) => {
        const track = routes[trip.call.client] as Track;
        trip.s += (SPEED * dt) / Math.max(1, track.length);
        if (trip.s < 1) return true;
        if (!trip.back && !trip.call.ok) {
          trip.back = true;
          trip.s = 0;
          return true;
        }
        return false;
      });
      pool.begin();
      for (const trip of trips) {
        const track = routes[trip.call.client] as Track;
        const [x, y, a] = track.at(trip.back ? 1 - trip.s : trip.s);
        const tone = trip.back ? "fail" : trip.call.attempt > 0 ? "retry" : "";
        pool.draw(x, y, trip.back ? a + 180 : a, trip.back, tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      reset();
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-description");
      attr(crack, "stroke-dasharray", null);
      kit.restore();
    },
  };
}
