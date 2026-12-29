/** The frame loop of the home pictures: at most 30 frames a second, and rest without a visitor. */
export const FRAME_MS = 1000 / 30;
export const REST_MS = 20_000;
/** A vsync can come a little early. Without this slack a 60 Hz screen would drop to 20. */
const SLACK_MS = 2;

export interface Clock {
  now(): number;
  frame(run: (now: number) => void): number;
  cancelFrame(id: number): void;
  wait(run: () => void, ms: number): number;
  cancelWait(id: number): void;
}
const browser: Clock = {
  now: () => performance.now(),
  frame: (run) => requestAnimationFrame(run),
  cancelFrame: (id) => cancelAnimationFrame(id),
  wait: (run, ms) => window.setTimeout(run, ms),
  cancelWait: (id) => clearTimeout(id),
};

export interface Pace {
  setActive(active: boolean): void;
  /** The visitor touched the picture: run for another period. */
  wake(): void;
  readonly running: boolean;
}

/**
 * `draw` gets the seconds since the last frame and says if this frame is a complete picture.
 * The story returns to that picture every `cycleMs`, so the loop can rest on it and still
 * stop inside the limit.
 */
export function createPace(
  draw: (seconds: number) => boolean,
  cycleMs: number,
  clock: Clock = browser,
): Pace {
  let active = false,
    running = false,
    frame = 0,
    timer = 0,
    last = 0,
    touched = 0;
  const halt = () => {
    running = false;
    clock.cancelFrame(frame);
    clock.cancelWait(timer);
  };
  const next = (now: number) => {
    if (!running) return;
    const idle = now - touched;
    if (idle >= REST_MS) return halt();
    if (last && now - last < FRAME_MS - SLACK_MS) {
      frame = clock.frame(next);
      return;
    }
    const complete = draw(last ? Math.min(0.1, (now - last) / 1000) : 0);
    last = now;
    if (complete && idle >= REST_MS - cycleMs) return halt();
    // Sleep through the screen refresh between two frames.
    timer = clock.wait(() => {
      frame = clock.frame(next);
    }, FRAME_MS - 10);
  };
  const start = () => {
    touched = clock.now();
    if (running || !active) return;
    running = true;
    last = 0;
    frame = clock.frame(next);
  };
  return {
    setActive(value) {
      if (active === value) return;
      active = value;
      if (active) start();
      else halt();
    },
    wake: start,
    get running() {
      return running;
    },
  };
}

/** The visitor's acts on one picture. */
export function onInteraction(root: HTMLElement, run: () => void): () => void {
  const events = ["pointermove", "pointerdown"] as const;
  for (const name of events) root.addEventListener(name, run, { passive: true });
  return () => {
    for (const name of events) root.removeEventListener(name, run);
  };
}

/** Names of the renderers that draw WebGL on the processor. */
export const isSoftwareRenderer = (name: string): boolean =>
  /swiftshader|llvmpipe|softpipe|software|basic render/iu.test(name);

/** A WebGL 2 context on graphics hardware, or null. In software the still picture stays. */
export function hardwareContext(canvas: HTMLCanvasElement): WebGL2RenderingContext | null {
  const context = canvas.getContext("webgl2", {
    alpha: true,
    antialias: true,
    powerPreference: "low-power",
    failIfMajorPerformanceCaveat: true,
  });
  if (!context) return null;
  const info = context.getExtension("WEBGL_debug_renderer_info");
  const name = context.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : context.RENDERER);
  if (!isSoftwareRenderer(String(name))) return context;
  context.getExtension("WEBGL_lose_context")?.loseContext();
  return null;
}
