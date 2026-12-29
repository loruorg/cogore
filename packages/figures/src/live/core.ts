import { type Camera, cameraFrom, project, type Vec3 } from "../iso";

/**
 * The live side of a figure: one rAF loop, only while the figure is on screen and the
 * page is visible, stopped when everything has settled. All motion is time-based.
 */
export interface Host {
  root: HTMLElement;
  svg: SVGSVGElement;
  cam: Camera;
  /** The focusable, tappable area around the drawing. */
  stage: HTMLElement;
  locale: string;
  /** Reduced motion: from the device or the in-app setting. */
  reduced(): boolean;
  /** Wakes the loop after input. */
  kick(): void;
  /** Writes the readout only when its text changes. */
  say(text: string): void;
  find<T extends Element>(selector: string): T | null;
  all<T extends Element>(selector: string): T[];
}

export interface Controller {
  /** Advances by dt seconds. Returns true while it needs more frames. */
  tick(dt: number, now: number): boolean;
  /** Called when reduced motion turns on or off. */
  motion?(reduced: boolean): void;
  destroy?(): void;
}

export type Factory = (host: Host) => Controller;

const reducedQuery =
  typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;

export function isReduced(): boolean {
  return (
    Boolean(reducedQuery?.matches) || document.documentElement.dataset.reducedMotion === "true"
  );
}

/** Starts a figure. Returns a function that stops it and removes its listeners. */
export function start(root: HTMLElement, factory: Factory): () => void {
  const svg = root.querySelector<SVGSVGElement>("svg.fx-svg");
  const stage = root.querySelector<HTMLElement>(".fx-stage") ?? root;
  if (!svg) return () => {};
  const readout = root.querySelector<HTMLElement>("[data-fx-readout]");
  let frame = 0;
  let last = 0;
  let visible = false;
  let active = true;
  let lastText = readout?.textContent ?? "";
  let lastSaid = 0;
  let pending = "";
  const host: Host = {
    root,
    svg,
    stage,
    cam: cameraFrom(svg.dataset.cam ?? ""),
    locale: document.documentElement.lang || "en",
    reduced: isReduced,
    kick: () => {
      active = true;
      run();
    },
    say: (text) => {
      // Numbers that change every frame cannot be read: write at most 8 times a second, and
      // always the last value once things settle (the loop calls say on its last frame).
      if (!readout || text === lastText) return;
      pending = text;
      const now = performance.now();
      if (now - lastSaid < 125 && active) return;
      lastSaid = now;
      lastText = text;
      pending = "";
      readout.textContent = text;
    },
    find: <T extends Element>(selector: string) => svg.querySelector<T>(selector),
    all: <T extends Element>(selector: string) => [...svg.querySelectorAll<T>(selector)],
  };
  const controller = factory(host);
  const loop = (now: number) => {
    frame = 0;
    if (!visible || document.hidden) return;
    // Clamp dt so a background tab or a long task never jumps the motion.
    const dt = last ? Math.min(0.05, (now - last) / 1000) : 1 / 60;
    last = now;
    active = controller.tick(dt, now);
    if (pending && readout) {
      // Flush a held readout once it is old enough, or when the loop stops.
      if (!active || now - lastSaid >= 125) {
        lastSaid = now;
        lastText = pending;
        readout.textContent = pending;
        pending = "";
      }
    }
    if (active) frame = requestAnimationFrame(loop);
  };
  const run = () => {
    if (!frame && visible && active && !document.hidden) {
      last = 0;
      frame = requestAnimationFrame(loop);
    }
  };
  const observer = new IntersectionObserver(
    (entries) => {
      // The newest entry wins: one callback can carry a leave and a return.
      visible = Boolean(entries[entries.length - 1]?.isIntersecting);
      if (visible) run();
    },
    { rootMargin: "120px 0px" },
  );
  observer.observe(root);
  const onVisibility = () => {
    if (!document.hidden) run();
  };
  const onMotion = () => {
    controller.motion?.(isReduced());
    host.kick();
  };
  document.addEventListener("visibilitychange", onVisibility);
  reducedQuery?.addEventListener("change", onMotion);
  const attributes = new MutationObserver(onMotion);
  attributes.observe(document.documentElement, { attributeFilter: ["data-reduced-motion"] });
  root.dataset.fxLive = "";
  return () => {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    observer.disconnect();
    attributes.disconnect();
    document.removeEventListener("visibilitychange", onVisibility);
    reducedQuery?.removeEventListener("change", onMotion);
    controller.destroy?.();
    delete root.dataset.fxLive;
  };
}

/** Exponential follow toward a target with time constant tau (s). */
export function follow(value: number, target: number, dt: number, tau: number): number {
  if (tau <= 0) return target;
  const next = value + (target - value) * (1 - Math.exp(-dt / tau));
  return Math.abs(next - target) < 1e-4 ? target : next;
}

export const clamp = (value: number, low = 0, high = 1) => Math.min(high, Math.max(low, value));
/** Ease out. */
export const easeOut = (p: number) => 1 - (1 - clamp(p)) ** 3;
export const easeInOut = (p: number) => {
  const x = clamp(p);
  return x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2;
};

/** A world offset as an SVG translate. */
export function offset(cam: Camera, [x, y, z]: Vec3): string {
  const a = project(cam, [x, y, z]);
  const o = project(cam, [0, 0, 0]);
  return `translate(${(a[0] - o[0]).toFixed(2)} ${(a[1] - o[1]).toFixed(2)})`;
}

/** A path along world points with lengths, for marks that travel at constant speed. */
export class Track {
  readonly points: [number, number][];
  readonly lengths: number[];
  readonly angles: number[];
  readonly length: number;
  constructor(cam: Camera, world: readonly Vec3[]) {
    this.points = world.map((point) => project(cam, point));
    this.lengths = [0];
    this.angles = [];
    let sum = 0;
    for (let i = 1; i < this.points.length; i++) {
      const a = this.points[i - 1] as [number, number];
      const b = this.points[i] as [number, number];
      sum += Math.hypot(b[0] - a[0], b[1] - a[1]);
      this.lengths.push(sum);
      this.angles.push((Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI);
    }
    this.length = sum;
  }
  /** Screen point and angle at fraction s (0 to 1) of the length. */
  at(s: number): [number, number, number] {
    const d = clamp(s) * this.length;
    let i = 1;
    while (i < this.lengths.length - 1 && (this.lengths[i] as number) < d) i++;
    const a = this.points[i - 1] as [number, number];
    const b = this.points[i] as [number, number];
    const from = this.lengths[i - 1] as number;
    const span = (this.lengths[i] as number) - from || 1;
    const t = (d - from) / span;
    return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, this.angles[i - 1] ?? 0];
  }
}

const SVG_NS = "http://www.w3.org/2000/svg";

/**
 * Traffic marks. All marks of one kind are one path (a short dash per mark), so a frame
 * writes a few attributes instead of one per mark.
 */
export class MarkPool {
  private readonly paths = new Map<string, SVGPathElement>();
  private readonly parts = new Map<string, string[]>();
  constructor(
    private readonly layer: SVGGElement,
    readonly size: number,
  ) {
    layer.replaceChildren();
  }
  begin() {
    for (const list of this.parts.values()) list.length = 0;
  }
  /** One mark this frame. `back` marks are responses (smaller), `tone` colors them. */
  draw(x: number, y: number, angle: number, back = false, tone = "", scale = 1) {
    const key = `${back ? "b" : "g"}${tone}`;
    let list = this.parts.get(key);
    if (!list) {
      list = [];
      this.parts.set(key, list);
    }
    if (list.length >= this.size) return;
    const half = (back ? 2.2 : 3) * scale;
    const a = (angle * Math.PI) / 180;
    const dx = Math.cos(a) * half;
    const dy = Math.sin(a) * half;
    list.push(
      `M${(x - dx).toFixed(1)} ${(y - dy).toFixed(1)}L${(x + dx).toFixed(1)} ${(y + dy).toFixed(1)}`,
    );
  }
  end() {
    for (const [key, list] of this.parts) {
      let path = this.paths.get(key);
      if (!path) {
        if (!list.length) continue;
        path = document.createElementNS(SVG_NS, "path");
        path.setAttribute("class", key[0] === "b" ? "mk mk-back" : "mk");
        const tone = key.slice(1);
        if (tone) path.dataset.tone = tone;
        this.layer.append(path);
        this.paths.set(key, path);
      }
      attr(path, "d", list.join(""));
    }
  }
}

/** A seeded random source, so a loop replays the same way each time. */
export function seeded(seed = 7) {
  let state = seed;
  return () => {
    state = (state * 16807) % 2147483647;
    return state / 2147483647;
  };
}

/**
 * Makes the stage a control: a switch, a slider or a group of choices, with its label and
 * keys. JavaScript adds the role, so with JavaScript off the drawing is not a dead control.
 */
export function control(
  host: Host,
  role: "switch" | "slider" | "button",
  label: string,
  onKey: (event: KeyboardEvent) => boolean,
  onTap: (event: PointerEvent) => void,
) {
  const { stage } = host;
  stage.tabIndex = 0;
  stage.setAttribute("role", role);
  stage.setAttribute("aria-label", label);
  stage.dataset.fxControl = role;
  const key = (event: KeyboardEvent) => {
    if (onKey(event)) {
      event.preventDefault();
      host.kick();
    }
  };
  let down: { x: number; y: number; id: number } | null = null;
  const press = (event: PointerEvent) => {
    if (event.button !== 0) return;
    down = { x: event.clientX, y: event.clientY, id: event.pointerId };
  };
  const release = (event: PointerEvent) => {
    // A tap, not a scroll: the pointer stayed within 10 px.
    if (
      down &&
      down.id === event.pointerId &&
      Math.hypot(event.clientX - down.x, event.clientY - down.y) < 10
    ) {
      onTap(event);
      host.kick();
    }
    down = null;
  };
  const cancel = () => {
    down = null;
  };
  stage.addEventListener("keydown", key);
  stage.addEventListener("pointerdown", press);
  stage.addEventListener("pointerup", release);
  stage.addEventListener("pointercancel", cancel);
  return () => {
    stage.removeEventListener("keydown", key);
    stage.removeEventListener("pointerdown", press);
    stage.removeEventListener("pointerup", release);
    stage.removeEventListener("pointercancel", cancel);
    stage.removeAttribute("role");
    stage.removeAttribute("tabindex");
    stage.removeAttribute("aria-label");
    delete stage.dataset.fxControl;
  };
}

export interface SliderOptions {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  /** Words for the screen reader, for example "280 requests per second". */
  text(value: number): string;
  change(value: number): void;
}

/**
 * Makes the stage a slider: arrows and Page keys step, Home and End jump, a horizontal drag
 * moves one step per 28 px, and a tap steps up and wraps to the start (touch has no keys).
 */
export function slider(host: Host, options: SliderOptions) {
  const { stage } = host;
  let value = options.value;
  const set = (next: number) => {
    const clamped = Math.min(options.max, Math.max(options.min, next));
    const snapped = Math.round(clamped / options.step) * options.step;
    const fixed = Number(snapped.toFixed(6));
    stage.setAttribute("aria-valuenow", String(fixed));
    stage.setAttribute("aria-valuetext", options.text(fixed));
    if (fixed === value) return;
    value = fixed;
    options.change(value);
    host.kick();
  };
  stage.setAttribute("aria-valuemin", String(options.min));
  stage.setAttribute("aria-valuemax", String(options.max));
  stage.setAttribute("aria-orientation", "horizontal");
  let drag: { x: number; from: number; moved: boolean; id: number } | null = null;
  const release = control(
    host,
    "slider",
    options.label,
    (event) => {
      const big =
        options.step * Math.max(1, Math.round((options.max - options.min) / options.step / 4));
      const keys: Record<string, number> = {
        ArrowRight: value + options.step,
        ArrowUp: value + options.step,
        ArrowLeft: value - options.step,
        ArrowDown: value - options.step,
        PageUp: value + big,
        PageDown: value - big,
        Home: options.min,
        End: options.max,
      };
      const next = keys[event.key];
      if (next === undefined) return false;
      set(next);
      return true;
    },
    () => {
      if (drag?.moved) return;
      set(value + options.step > options.max + 1e-9 ? options.min : value + options.step);
    },
  );
  const down = (event: PointerEvent) => {
    drag = { x: event.clientX, from: value, moved: false, id: event.pointerId };
  };
  const move = (event: PointerEvent) => {
    if (!drag || drag.id !== event.pointerId) return;
    const dx = event.clientX - drag.x;
    if (!drag.moved && Math.abs(dx) < 10) return;
    drag.moved = true;
    set(drag.from + Math.round(dx / 28) * options.step);
  };
  const up = () => {
    // The tap handler runs first on the same pointerup; clear the drag after it.
    setTimeout(() => {
      drag = null;
    });
  };
  stage.addEventListener("pointerdown", down);
  stage.addEventListener("pointermove", move);
  stage.addEventListener("pointerup", up);
  stage.addEventListener("pointercancel", up);
  set(value);
  return {
    get value() {
      return value;
    },
    set,
    release() {
      release();
      stage.removeEventListener("pointerdown", down);
      stage.removeEventListener("pointermove", move);
      stage.removeEventListener("pointerup", up);
      stage.removeEventListener("pointercancel", up);
      for (const name of [
        "aria-valuemin",
        "aria-valuemax",
        "aria-valuenow",
        "aria-valuetext",
        "aria-orientation",
      ])
        stage.removeAttribute(name);
    },
  };
}

/** A mark that runs one track, forward or back, then calls `done`. */
export interface Run {
  track: Track;
  s: number;
  back: boolean;
  speed: number;
  tone?: string;
  /** Seconds to wait before it starts moving. */
  delay?: number;
  done?: () => void;
}

/** Moves runs at constant speed (view-box units per second) and draws them. */
export class Runs {
  items: Run[] = [];
  add(run: Run) {
    this.items.push(run);
  }
  step(dt: number) {
    const next: Run[] = [];
    for (const run of this.items) {
      if (run.delay && run.delay > 0) {
        run.delay -= dt;
        next.push(run);
        continue;
      }
      run.s += (run.speed * dt) / Math.max(1, run.track.length);
      if (run.s >= 1) run.done?.();
      else next.push(run);
    }
    this.items = next;
  }
  draw(pool: MarkPool) {
    for (const run of this.items) {
      if (run.delay && run.delay > 0) continue;
      const [x, y, a] = run.track.at(run.back ? 1 - run.s : run.s);
      pool.draw(x, y, run.back ? a + 180 : a, run.back, run.tone ?? "");
    }
  }
  clear() {
    this.items = [];
  }
}

/** Sets a package's heat (0 to 1) when it changes enough to see. */
export function heat(element: Element | null, value: number) {
  if (!(element instanceof SVGElement)) return;
  // 25 steps: each step restyles the whole part, and a smaller step does not show.
  const text = (Math.round(clamp(value) * 25) / 25).toFixed(2);
  if (element.style.getPropertyValue("--heat") !== text) element.style.setProperty("--heat", text);
}

/** Exponential gap for random (Poisson) arrivals. */
export function gap(mean: number, random: () => number): number {
  return -Math.log(1 - Math.min(0.999, random())) * mean;
}

/** Context most chapter controllers share: tracks from world points, a mark pool that
 * gives way to the static marks under reduced motion, and the readout template. */
export function stageKit(host: Host, top: number) {
  const layer = host.find<SVGGElement>('[data-k="marks"]');
  const readout = host.root.querySelector<HTMLElement>("[data-fx-readout]");
  const still = layer?.innerHTML ?? "";
  let pool: MarkPool | null = null;
  return {
    layer,
    template: readout?.dataset.template ?? "",
    word: (name: string) => readout?.getAttribute(`data-w-${name}`) ?? "",
    track: (points: readonly (readonly [number, number])[]) =>
      new Track(
        host.cam,
        points.map(([x, y]) => [x, y, top + 0.3] as const),
      ),
    /** The pool for this frame, or null under reduced motion (the static marks stay). */
    pool(reduced: boolean, size = 48): MarkPool | null {
      if (!layer) return null;
      if (reduced) {
        if (pool) {
          layer.innerHTML = still;
          pool = null;
        }
        return null;
      }
      pool ??= new MarkPool(layer, size);
      return pool;
    },
    restore() {
      if (layer) layer.innerHTML = still;
    },
  };
}

/** Shows or hides a part that lands on its footprint or lifts away. `t` runs 0 (away) to 1 (on). */
export function landing(cam: Camera, part: SVGGElement, t: number, height = 22) {
  if (t <= 0) {
    if (part.style.display !== "none") part.style.display = "none";
    return;
  }
  if (part.style.display) part.style.display = "";
  if (t >= 1) part.removeAttribute("transform");
  else part.setAttribute("transform", offset(cam, [0, 0, height * (1 - easeOut(t))]));
}

/** Writes an attribute only when it changes (null removes it), so idle frames touch no style. */
export function attr(element: Element | null | undefined, name: string, value: string | null) {
  if (!element) return;
  const now = element.getAttribute(name);
  if (value === null) {
    if (now !== null) element.removeAttribute(name);
  } else if (now !== value) element.setAttribute(name, value);
}

/** Sets or clears a `data-on` flag. */
export function flag(element: Element | null | undefined, on: boolean) {
  attr(element, "data-on", on ? "" : null);
}
