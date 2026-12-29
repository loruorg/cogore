import { TOP } from "../figures/layouts";
import { CANARY, canary, CANARY_LAYOUT as L, serverRoute } from "../models/canary";
import { fill, num, percent, span } from "../models/format";
import { attr, type Controller, control, flag, type Host, landing, Runs, stageKit } from "./core";

const SPEED = 110;
/** Screen seconds for one real second: a health check every 0.4 s, a boot of 7.2 s. */
const SCALE = 0.08;
const EVERY = 0.09;
const LAND = 0.45;
const HOLD = 1.6;

type Phase = "deploy" | "serve" | "boot" | "hold";

/**
 * A canary: the new build lands on one server and gets one request in 20. Its requests fail;
 * each health check fails and lights a strike; after three the balancer takes it out. All at
 * once: every server gets the new build, every request fails, and after three strikes the
 * balancer has no server left until the old build boots again. A tap changes the method.
 */
export default function canaryLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const n = CANARY.servers;
  const parts = Array.from({ length: n }, (_, k) => host.find<SVGGElement>(`[data-k="srv-${k}"]`));
  const pads = Array.from({ length: n }, (_, k) => host.find<SVGPathElement>(`[data-ver="${k}"]`));
  const lanes = Array.from({ length: n }, (_, k) =>
    host.find<SVGPathElement>(`[data-lane="${k}"]`),
  );
  const strikes = Array.from({ length: n }, (_, k) =>
    Array.from({ length: CANARY.strikes }, (_, i) =>
      host.find<SVGPathElement>(`[data-sk="${k}-${i}"]`),
    ),
  );
  const inLane = kit.track([
    [33.2, L.in],
    [L.lb.x - 1, L.in],
  ]);
  const outLane = kit.track([
    [L.lb.x - 1, L.out],
    [33.2, L.out],
  ]);
  const routes = Array.from({ length: n }, (_, k) => kit.track(serverRoute(k)));
  let reduced = host.reduced();
  let on: boolean = CANARY.start;
  let phase: Phase = "hold";
  let clock = 0;
  const placed: number[] = Array.from({ length: n }, (_, k) => (k === CANARY.canary ? 0 : 1));
  const up = placed.map((value) => value > 0);
  const fresh = Array.from({ length: n }, () => false);
  const hits: number[] = Array.from({ length: n }, (_, k) =>
    k === CANARY.canary ? CANARY.strikes : 0,
  );
  let check = 0;
  let next = 0;
  let turn = 0;
  const runs = new Runs();

  const end = () => {
    runs.clear();
    for (let k = 0; k < n; k++) {
      const out = on ? k === CANARY.canary : false;
      up[k] = !out;
      placed[k] = out ? 0 : 1;
      fresh[k] = false;
      hits[k] = on && k === CANARY.canary ? CANARY.strikes : 0;
    }
    phase = "hold";
    clock = 0;
  };
  const flip = () => {
    on = !on;
    end();
    if (!reduced) clock = HOLD;
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      flip();
      return true;
    },
    flip,
  );

  const serving = () => {
    const live: number[] = [];
    for (let k = 0; k < n; k++) if (up[k] && (placed[k] ?? 0) >= 1) live.push(k);
    return live;
  };

  return {
    tick(dt) {
      attr(host.stage, "aria-checked", String(on));
      const model = canary(on);
      host.say(
        fill(kit.template, {
          mode: kit.word(on ? "on" : "off"),
          share: percent(model.share, host.locale),
          time: span(model.seconds, host.locale),
          failed: num(model.failed, host.locale),
        }),
      );
      if (reduced) end();
      for (let k = 0; k < n; k++) {
        const part = parts[k];
        if (part) landing(host.cam, part, placed[k] ?? 0);
        flag(pads[k], Boolean(fresh[k]));
        attr(lanes[k], "class", up[k] ? "tr" : "tr lane-off");
        strikes[k]?.forEach((cell, i) => {
          flag(cell, i < (hits[k] ?? 0));
        });
      }
      const pool = kit.pool(reduced, 40);
      if (!pool) return false;
      clock += dt;
      for (let k = 0; k < n; k++) {
        const goal = up[k] ? 1 : 0;
        placed[k] = Math.min(
          1,
          Math.max(0, (placed[k] ?? 0) + Math.sign(goal - (placed[k] ?? 0)) * (dt / LAND)),
        );
      }
      if (phase === "hold" && clock >= HOLD) {
        // A new deploy: the new build goes to the canary, or to every server.
        for (let k = 0; k < n; k++) {
          hits[k] = 0;
          if (on ? k === CANARY.canary : true) {
            fresh[k] = true;
            up[k] = true;
          }
        }
        phase = "deploy";
        clock = 0;
      } else if (phase === "deploy" && clock >= LAND) {
        phase = "serve";
        clock = 0;
        check = CANARY.checkS * SCALE;
      } else if (phase === "serve") {
        check -= dt;
        if (check <= 0) {
          check = CANARY.checkS * SCALE;
          let left = 0;
          for (let k = 0; k < n; k++) {
            if (!fresh[k] || !up[k]) continue;
            const route = routes[k];
            if (route)
              runs.add({ track: route, s: 0, back: false, speed: SPEED * 1.6, tone: "fail" });
            hits[k] = (hits[k] ?? 0) + 1;
            if ((hits[k] ?? 0) >= CANARY.strikes) up[k] = false;
            else left += 1;
          }
          if (!left) {
            phase = on ? "hold" : "boot";
            clock = 0;
            if (on) {
              const k = CANARY.canary;
              fresh[k] = false;
            }
          }
        }
      } else if (phase === "boot" && clock >= CANARY.bootS * SCALE) {
        // The old build is back on every server.
        for (let k = 0; k < n; k++) {
          fresh[k] = false;
          up[k] = true;
          hits[k] = 0;
        }
        phase = "hold";
        clock = 0;
      }
      next -= dt;
      if (next <= 0) {
        next = EVERY;
        const live = serving();
        // One request in 20 goes to the canary while it serves.
        const canaryLive = live.includes(CANARY.canary) && on;
        turn += 1;
        const pick =
          canaryLive && turn % 20 === 0
            ? CANARY.canary
            : live.filter((k) => !(on && k === CANARY.canary))[turn % Math.max(1, live.length)];
        runs.add({
          track: inLane,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            const route = pick === undefined ? undefined : routes[pick];
            if (pick === undefined || !route || !up[pick]) {
              runs.add({ track: outLane, s: 0, back: false, speed: SPEED, tone: "fail" });
              return;
            }
            const bad = Boolean(fresh[pick]);
            runs.add({
              track: route,
              s: 0,
              back: false,
              speed: SPEED,
              done: () =>
                runs.add({
                  track: route,
                  s: 0,
                  back: true,
                  speed: SPEED,
                  tone: bad ? "fail" : "",
                  done: () =>
                    runs.add({
                      track: outLane,
                      s: 0,
                      back: false,
                      speed: SPEED,
                      tone: bad ? "fail" : "",
                    }),
                }),
            });
          },
        });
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
