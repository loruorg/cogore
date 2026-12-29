import { TOP } from "../figures/layouts";
import { BUCKET, bucket, BUCKET_LAYOUT as L, refillOnScreen } from "../models/bucket";
import { fill, num, span } from "../models/format";
import { attr, type Controller, flag, type Host, slider, stageKit } from "./core";

const SPEED = 90;
/** Guesses on screen per second: always more than the bucket refills. */
const GUESS = 1 / 7;

interface Mark {
  leg: "in" | "pass" | "back" | "tick";
  s: number;
}

/**
 * A token bucket: guesses stream in; each takes a token or turns back. A tick of the clock
 * puts a token back at the limit rate. Arrow keys or a drag change the limit.
 */
export default function bucketLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const tokens = host.all<SVGPathElement>("[data-token]");
  const lamp = host.find<SVGPathElement>('[data-k="lamp"]');
  const { limiter, auth, lanes, clock } = L;
  const input = kit.track([
    [33.2, lanes.guess],
    [limiter.x - 1, lanes.guess],
  ]);
  const back = kit.track([
    [limiter.x - 1, lanes.answer],
    [33.2, lanes.answer],
  ]);
  const pass = kit.track([
    [limiter.x + limiter.w + 3.2, lanes.answer],
    [auth.x - 1, lanes.answer],
  ]);
  const tick = kit.track([
    [clock.x + 5, clock.y],
    [clock.x + 5, limiter.y + limiter.d + 1],
  ]);
  let reduced = host.reduced();
  let index: number = BUCKET.start;
  let held = 1;
  let refill = 0;
  let next = 0;
  let marks: Mark[] = [];
  let rejectedFor = 0;

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: BUCKET.rates.length - 1,
    step: 1,
    value: index,
    text: (value) => num(bucket(value).rate, host.locale),
    change: (value) => {
      index = value;
    },
  });

  return {
    tick(dt) {
      const model = bucket(index);
      host.say(
        fill(kit.template, {
          rate: num(model.rate, host.locale),
          time: span(model.searchSeconds, host.locale),
        }),
      );
      tokens.forEach((token, i) => {
        flag(token, i < held);
      });
      attr(lamp, "data-state", rejectedFor > 0 ? "hot" : null);
      const pool = kit.pool(reduced, 32);
      if (!pool) return false;
      rejectedFor = Math.max(0, rejectedFor - dt);
      // The clock: one tick mark per token, at the limit rate (on screen).
      refill -= dt;
      while (refill <= 0) {
        refill += 1 / refillOnScreen(index);
        marks.push({ leg: "tick", s: 0 });
      }
      next -= dt;
      while (next <= 0) {
        next += GUESS;
        marks.push({ leg: "in", s: 0 });
      }
      marks = marks.filter((mark) => {
        const track =
          mark.leg === "in"
            ? input
            : mark.leg === "back"
              ? back
              : mark.leg === "pass"
                ? pass
                : tick;
        mark.s += (SPEED * dt) / Math.max(1, track.length);
        if (mark.s < 1) return true;
        if (mark.leg === "tick") {
          held = Math.min(BUCKET.burst, held + 1);
          return false;
        }
        if (mark.leg === "in") {
          // A token lets the guess through; with none, it turns back.
          if (held > 0) {
            held -= 1;
            mark.leg = "pass";
          } else {
            mark.leg = "back";
            rejectedFor = 0.4;
          }
          mark.s = 0;
          return true;
        }
        return false;
      });
      pool.begin();
      for (const mark of marks) {
        const track =
          mark.leg === "in"
            ? input
            : mark.leg === "back"
              ? back
              : mark.leg === "pass"
                ? pass
                : tick;
        const [x, y, a] = track.at(mark.s);
        pool.draw(
          x,
          y,
          a,
          mark.leg === "back" || mark.leg === "tick",
          mark.leg === "back" ? "fail" : "",
        );
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        marks = [];
        held = 1;
      }
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
