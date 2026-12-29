import { TOP } from "../figures/layouts";
import { fill } from "../models/format";
import {
  CONNS,
  POOL_DEFAULT,
  POOL_SETS,
  type PoolSet,
  poolRoutes,
  poolValues,
  SANDBOX,
  type SlotTone,
} from "../models/pool";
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
const LAND = 0.4;
/** Seconds between two flips when the pads and slots change after a mode switch. */
const FLIP = 0.03;
/** The last plan units of a refused connection turn the fail tone. */
const FAIL_TAIL = 24;
/** Sandbox times in the figure: a boot, a run, the gap between bursts. */
const BOOT = 0.6;
const RUN = 0.9;
const BURST = 3.2;

interface Mark {
  track: Track;
  s: number;
  tone: string;
  back?: boolean;
  /** Turns the fail tone at the end and stops there. */
  fails?: boolean;
  after?: () => void;
}

const TONES = ["data-on", "data-hot", "data-run"] as const;
const paint = (element: Element | null | undefined, value: SlotTone | undefined) => {
  for (const name of TONES) attr(element, name, name === `data-${value ?? ""}` ? "" : null);
};

/**
 * Callers open connections or send work to a target with a bank of slots. A tap switches the
 * design: the pooler or the batch pool lands on its footprint, and pads and slots change one
 * by one. Refused connections turn the fail tone; checkout requests that wait behind batch
 * stack at the pool input; a run waits while a cold sandbox boots.
 */
export default function poolLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const ref = readSet(host.svg, POOL_SETS, POOL_DEFAULT);
  const set = POOL_SETS[ref.id] as PoolSet;
  const middle = host.find<SVGGElement>('[data-k="middle"]');
  /** Every pad and slot with its tone in a mode, in flip order. */
  const items: { element: Element | null; tone: (mode: number) => SlotTone | undefined }[] = [];
  set.modes[0].callers.forEach((pads, r) => {
    pads.forEach((_, p) => {
      items.push({
        element: host.find(`[data-c="${r}-${p}"]`),
        tone: (m) => set.modes[m]?.callers[r]?.[p],
      });
    });
  });
  set.modes[0].slots.forEach((_, i) => {
    items.push({ element: host.find(`[data-s="${i}"]`), tone: (m) => set.modes[m]?.slots[i] });
  });
  set.modes[0].extra.forEach((_, i) => {
    items.push({ element: host.find(`[data-x="${i}"]`), tone: (m) => set.modes[m]?.extra[i] });
  });
  const flips = items.map(() => 0);
  const routes = poolRoutes(set);
  const random = seeded(29);
  let reduced = host.reduced();
  let mode = ref.mode;
  let placed = set.modes[mode]?.middle ? 1 : 0;
  let marks: Mark[] = [];
  let next = 0;
  let next2 = 0;
  /** Checkout requests that wait at the shared pool input. */
  let held = 0;
  let release = 0;
  /** Sandboxes: live slot tones and their timers, runs that wait for a boot. */
  const slots: SlotTone[] = [...(set.modes[mode]?.slots ?? [])];
  const timers = slots.map(() => 0);
  let waiting = 0;
  let burst = 0;
  let queued = 0;

  const send = (track: Track | undefined, o: Omit<Mark, "track" | "s"> = { tone: "" }) => {
    if (track) marks.push({ track, s: 0, ...o });
  };

  const tracks = (() => {
    if (routes.kind === "replicas")
      return {
        kind: "replicas" as const,
        direct: routes.stubs.map((_, r) => kit.track(routes.path(r, true))),
        pooled: routes.stubs.map((_, r) => kit.track(routes.path(r, false))),
        links: routes.links.map((link) => kit.track(link)),
      };
    if (routes.kind === "split")
      return {
        kind: "split" as const,
        checkout: kit.track(routes.checkout),
        common: kit.track(routes.common),
        shared: kit.track(routes.shared),
        own: kit.track(routes.own),
      };
    return {
      kind: "sandbox" as const,
      run: kit.track(routes.run),
      answer: kit.track(routes.answer),
    };
  })();

  const resetSandbox = () => {
    const now = set.modes[mode]?.slots ?? [];
    now.forEach((value, i) => {
      slots[i] = value;
      timers[i] = 0;
    });
    waiting = 0;
    queued = 0;
    burst = 0;
  };

  const switchTo = (value: number) => {
    if (value === mode) return;
    mode = value;
    items.forEach((_, i) => {
      flips[i] = reduced ? 0 : i * FLIP;
    });
    marks = [];
    held = 0;
    if (routes.kind === "sandbox") resetSandbox();
  };
  const releaseControl = control(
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

  /** Sandbox: take a warm slot, or boot a cold one while the run waits. */
  const startRun = () => {
    const warm = slots.indexOf("on");
    if (warm >= 0) {
      slots[warm] = "run";
      timers[warm] = RUN;
      return;
    }
    const cold = slots.indexOf("");
    if (cold < 0) return;
    slots[cold] = "hot";
    timers[cold] = BOOT;
    waiting += 1;
  };

  const step = (dt: number) => {
    const m = set.modes[mode] ?? set.modes[1];
    if (tracks.kind === "replicas") {
      next -= dt;
      if (next <= 0) {
        next += 0.13 * (0.7 + random() * 0.6);
        const r = Math.floor(random() * CONNS.replicas);
        const refused = m.callers[r]?.[0] === "hot";
        if (placed >= 1 && m.middle) send(tracks.pooled[r]);
        else send(tracks.direct[r], { tone: "", fails: refused });
      }
      if (placed >= 1 && m.middle) {
        // The pooler holds 80 of the 240 connections: a third of the marks go on.
        next2 -= dt;
        if (next2 <= 0) {
          next2 += 0.39 * (0.7 + random() * 0.6);
          send(tracks.links[Math.floor(random() * tracks.links.length)]);
        }
      }
    } else if (tracks.kind === "split") {
      next -= dt;
      if (next <= 0) {
        next += 0.5 * (0.7 + random() * 0.6);
        send(tracks.checkout, {
          tone: "",
          after: () => {
            if (!m.middle) held = Math.min(5, held + 1);
          },
        });
      }
      next2 -= dt;
      if (next2 <= 0) {
        // Batch sends four times the checkout rate.
        next2 += 0.125 * (0.7 + random() * 0.6);
        const own = placed >= 1 && m.middle;
        send(tracks.common, {
          tone: "",
          after: () => send(own ? tracks.own : tracks.shared),
        });
      }
      if (held > 0) {
        release -= dt;
        if (release <= 0) {
          release = 1.2;
          held -= 1;
        }
      }
    } else {
      burst -= dt;
      if (burst <= 0) {
        burst = BURST;
        // A burst of two runs: as many as the warm pool holds.
        queued = SANDBOX.warm;
      }
      if (queued > 0) {
        next -= dt;
        if (next <= 0) {
          next = 0.3;
          queued -= 1;
          send(tracks.run, { tone: "", after: startRun });
        }
      }
      slots.forEach((value, i) => {
        if (!timers[i]) return;
        timers[i] = Math.max(0, (timers[i] ?? 0) - dt);
        if (timers[i]) return;
        if (value === "hot") {
          if (waiting > 0) {
            // The boot is done: the run that waited starts on this sandbox.
            waiting -= 1;
            slots[i] = "run";
            timers[i] = RUN;
          } else slots[i] = "on";
        } else if (value === "run") {
          // Used once: the sandbox goes away, and the answer goes back.
          slots[i] = "";
          send(tracks.answer, { tone: "", back: true });
          const warm = slots.filter((s) => s === "on").length;
          const booting = slots.filter((s) => s === "hot").length - waiting;
          if (warm + booting < (mode === 1 ? SANDBOX.warm : 0)) {
            // A new sandbox boots in the next free place, not in the one just used.
            const order = slots.map((_, k) => (i + 1 + k) % slots.length);
            const cold = order.find((k) => slots[k] === "" && k !== i) ?? -1;
            if (cold >= 0) {
              slots[cold] = "hot";
              timers[cold] = BOOT;
            }
          }
        }
      });
    }
    const out: Mark[] = [];
    for (const mark of marks) {
      mark.s += (SPEED * dt) / Math.max(1, mark.track.length);
      if (mark.s < 1) out.push(mark);
      else mark.after?.();
    }
    marks = out.slice(-38);
  };

  return {
    tick(dt) {
      const m = set.modes[mode] ?? set.modes[1];
      attr(host.stage, "aria-checked", String(mode === set.modes.length - 1));
      host.say(fill(kit.template, poolValues(ref.id, mode, host.locale, kit.word)));
      let settling = false;
      const live = routes.kind === "sandbox" && !reduced;
      items.forEach((item, i) => {
        const wait = (flips[i] ?? 0) - dt;
        flips[i] = Math.max(0, wait);
        if (wait > 0) {
          settling = true;
          return;
        }
        const key = item.element?.getAttribute("data-s");
        if (live && key !== null && key !== undefined) paint(item.element, slots[Number(key)]);
        else if (live && item.element?.hasAttribute("data-c"))
          paint(item.element, waiting > 0 ? "hot" : "on");
        else paint(item.element, item.tone(mode));
      });
      const target = m.middle ? 1 : 0;
      placed = reduced ? target : clamp(placed + Math.sign(target - placed) * (dt / LAND));
      if (placed !== target) settling = true;
      if (middle) landing(host.cam, middle, placed);
      for (const name of ["shared", "own"] as const) {
        const on = (name === "own") === (m.middle && placed >= 1);
        attr(host.find(`[data-route="${name}"]`), "data-on", on ? "" : null);
      }
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      step(dt);
      pool.begin();
      for (const mark of marks) {
        const [x, y, a] = mark.track.at(mark.s);
        const failing = mark.fails && (1 - mark.s) * mark.track.length < FAIL_TAIL;
        pool.draw(x, y, a, Boolean(mark.back), failing ? "fail" : mark.tone);
      }
      // Requests that wait stack at the input pad of the pool.
      const stack =
        tracks.kind === "split" ? tracks.checkout : tracks.kind === "sandbox" ? tracks.run : null;
      const count = tracks.kind === "split" ? held : waiting;
      for (let k = 0; stack && k < count; k++) {
        const [x, y, a] = stack.at(1 - (k * 4 + 2) / Math.max(1, stack.length));
        pool.draw(x, y, a, false, "slow");
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      marks = [];
      held = 0;
      if (reduced) {
        flips.fill(0);
        resetSandbox();
      }
    },
    destroy() {
      releaseControl();
      host.stage.removeAttribute("aria-checked");
      kit.restore();
    },
  };
}
