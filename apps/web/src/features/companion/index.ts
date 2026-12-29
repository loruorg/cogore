import { type MarkPose, markFrame, restPose } from "@cogore/ui";
import { blinkLid, type CompanionState, duration, ease, type Motion, sample } from "./motion";

export type { CompanionState } from "./motion";

const parts = ["body", "wing", "head", "beak"] as const;
const shade = "var(--silk-muted, currentColor)";
const ns = "http://www.w3.org/2000/svg";

function surface(element: HTMLElement, size: number) {
  let svg = element.querySelector<SVGSVGElement>("svg[data-jay]");
  if (!svg) {
    svg = document.createElementNS(ns, "svg");
    svg.setAttribute("data-jay", "");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("fill-rule", "evenodd");
    svg.style.overflow = "visible";
    for (const part of parts) {
      const path = document.createElementNS(ns, "path");
      path.setAttribute("data-part", part);
      svg.append(path);
    }
    element.append(svg);
  }
  const small = size <= 16;
  const paths = parts.map((key) => svg.querySelector<SVGPathElement>(`path[data-part="${key}"]`));
  const accent = document.createElementNS(ns, "path");
  accent.setAttribute("fill", "var(--reward, currentColor)");
  svg.setAttribute("viewBox", small ? "0 0 16 16" : "0 0 96 96");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  return (pose: Readonly<MarkPose>, earned: boolean) => {
    const frame = markFrame(pose, small);
    if (earned) {
      if (!accent.parentNode) paths[0]?.after(accent);
      accent.setAttribute("d", frame.feather);
    } else if (accent.parentNode) accent.remove();
    for (const [i, key] of parts.entries()) {
      const path = paths[i];
      if (!path) continue;
      if (path.getAttribute("d") !== frame[key]) path.setAttribute("d", frame[key]);
      const fill = key === "body" || key === "beak" ? shade : "currentColor";
      if (path.getAttribute("fill") !== fill) path.setAttribute("fill", fill);
    }
  };
}

type Tick = (now: number) => void;
const active = new Set<Tick>();
let frameId = 0;
function tick(now: number) {
  for (const step of active) step(now);
  frameId = active.size ? requestAnimationFrame(tick) : 0;
}

const mounts = new WeakMap<HTMLElement, () => void>();
function attach(element: HTMLElement, size: number) {
  mounts.get(element)?.();
  const draw = surface(element, size);
  const media = matchMedia("(prefers-reduced-motion: reduce)");
  const root = document.documentElement;
  let visible = true;
  let state: Motion | undefined;
  let timer: number | undefined;
  let current = restPose,
    from = restPose;
  let blinkStart = -Infinity;
  let start = 0,
    aimTime = -Infinity,
    eye = 0,
    gaze = 0,
    lastFrame = 0;
  let targetX = 0,
    targetY = 0;
  let events: AbortController | undefined;
  const reduced = () => media.matches || root.dataset.reducedMotion === "true";
  const enabled = () => visible && !document.hidden && !reduced();
  const earned = () => state === "win" || state === "streak";
  function pause() {
    clearTimeout(timer);
    active.delete(step);
    if (!active.size && frameId) {
      cancelAnimationFrame(frameId);
      frameId = 0;
    }
  }
  function schedule() {
    if (!enabled()) return;
    active.add(step);
    if (!frameId) frameId = requestAnimationFrame(tick);
  }
  function wait() {
    if (state === "idle")
      timer = window.setTimeout(() => play("idle"), 1500 + Math.random() * 3500);
  }
  function step(now: number) {
    if (!element.isConnected) {
      stop();
      return;
    }
    const t = Math.max(0, (now - start) / 1000);
    const moving = state && (t < duration[state] || state === "think");
    const pose = { ...(state && moving ? sample(state, t % duration[state]) : restPose) };
    const aim = (now - aimTime) / 1000;
    const tracking = aim < 0.78;
    const dt = Math.max(0, Math.min(50, now - lastFrame));
    lastFrame = now;
    // The same time constant applies even if pointer events outnumber frames.
    const reach = 1 - Math.exp(-dt / 50);
    const release = ease((0.78 - aim) / 0.28);
    eye = (eye + (targetX - eye) * reach) * release;
    gaze = (gaze + (targetY - gaze) * reach) * release;
    pose.eye += eye;
    pose.gaze += gaze;
    pose.turn += eye * 0.78;
    pose.tilt += gaze * 6;
    const mix = ease(t / 0.125);
    if (mix < 1)
      for (const k of Object.keys(pose) as (keyof MarkPose)[])
        pose[k] = from[k] + (pose[k] - from[k]) * mix;
    const blinkTime = (now - blinkStart) / 1000;
    pose.lid = Math.max(pose.lid, blinkLid(blinkTime));
    current = pose;
    draw(current, earned() && !!moving);
    if (!moving && !tracking && blinkTime >= 0.165) {
      pause();
      wait();
    }
  }
  function resume() {
    pause();
    if (!enabled()) {
      current = restPose;
      draw(current, earned() && reduced());
      return;
    }
    if (state === "think" || state === "idle") play(state);
    else {
      current = restPose;
      draw(current, false);
    }
  }
  const observer = new IntersectionObserver(([entry]) => {
    if (entry && entry.isIntersecting !== visible) {
      visible = entry.isIntersecting;
      resume();
    }
  });
  let lastPreference = reduced();
  function syncPreference() {
    const next = reduced();
    if (next === lastPreference) return;
    lastPreference = next;
    resume();
  }
  const preference = new MutationObserver(syncPreference);
  function connect() {
    if (events) return;
    events = new AbortController();
    const { signal } = events;
    lastPreference = reduced();
    media.addEventListener("change", syncPreference, { signal });
    document.addEventListener("visibilitychange", resume, { signal });
    document.addEventListener(
      "pointermove",
      (e) => {
        if (state === "idle" && e.pointerType !== "touch") look(e.clientX, e.clientY);
      },
      { signal, passive: true },
    );
    document.addEventListener(
      "focusin",
      (e) => {
        if (state !== "idle" || !(e.target instanceof Element)) return;
        const box = e.target.getBoundingClientRect();
        look(box.x + box.width / 2, box.y + box.height / 2);
      },
      { signal },
    );
    observer.observe(element);
    preference.observe(root, { attributes: true, attributeFilter: ["data-reduced-motion"] });
    mounts.set(element, stop);
  }
  function play(next: Motion) {
    connect();
    pause();
    state = next;
    blinkStart = -Infinity;
    from = current;
    start = performance.now();
    aimTime = -Infinity;
    eye = gaze = 0;
    if (enabled()) schedule();
    else {
      current = restPose;
      draw(current, earned() && reduced());
    }
  }
  function look(x: number, y: number) {
    connect();
    if (!enabled()) return;
    const box = element.getBoundingClientRect();
    const dx = x - box.x - box.width / 2,
      dy = y - box.y - box.height / 2;
    const distance = Math.max(size * 0.52, Math.hypot(dx, dy));
    targetX = dx / distance;
    targetY = dy / distance;
    aimTime = performance.now();
    schedule();
  }
  function blink() {
    if (!enabled()) return;
    blinkStart = performance.now();
    schedule();
  }
  function stop() {
    pause();
    events?.abort();
    events = undefined;
    observer.disconnect();
    preference.disconnect();
    mounts.delete(element);
    state = undefined;
    aimTime = -Infinity;
    eye = gaze = 0;
    current = restPose;
    draw(current, false);
  }
  draw(current, false);
  return { play, look, blink, stop };
}

/** Pass viewport coordinates to look. stop restores the still and releases all listeners. */
export function mountCompanion(element: HTMLElement, { size }: { size: number }) {
  const { play, look, blink, stop } = attach(element, size);
  play("idle");
  return { play: (state: CompanionState) => play(state), look, blink, stop };
}

export function watchWordmark(element: HTMLElement, intro: boolean) {
  const link = element.closest("a");
  const header = element.closest("header");
  if (!link || !header) return;
  const jay = attach(element, 26);
  if (intro) jay.play("arrive");
  let loading = false;
  function busy(value: boolean) {
    if (loading === value) return;
    loading = value;
    if (loading) jay.play("think");
    else jay.stop();
  }
  const update = () => busy(header.getAttribute("aria-busy") === "true");
  new MutationObserver(update).observe(header, {
    attributes: true,
    attributeFilter: ["aria-busy"],
  });
  update();
  // On full page visits the old document remains visible until the first new byte.
  let pending: number | undefined;
  function loaded() {
    clearTimeout(pending);
    update();
  }
  window.navigation?.addEventListener("navigate", (event) => {
    if (event.hashChange || event.downloadRequest !== null || event.destination.sameDocument)
      return;
    clearTimeout(pending);
    pending = window.setTimeout(() => busy(true), 160);
    event.signal.addEventListener("abort", loaded, { once: true });
  });
  window.navigation?.addEventListener("navigateerror", loaded);
  window.addEventListener("pageshow", loaded);
  link.addEventListener("pointerenter", (e) => {
    if (loading || e.pointerType === "touch") return;
    jay.play("hop");
    jay.look(e.clientX, e.clientY);
  });
  link.addEventListener("pointermove", (e) => {
    if (!loading && e.pointerType !== "touch") jay.look(e.clientX, e.clientY);
  });
  link.addEventListener("focus", () => {
    if (loading || !link.matches(":focus-visible")) return;
    const box = link.getBoundingClientRect();
    jay.play("hop");
    jay.look(box.right, box.top);
  });
}
