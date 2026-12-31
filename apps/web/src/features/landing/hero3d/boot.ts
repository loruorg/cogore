import { fastGraphics } from "@cogore/board/graphics-speed";
import { boardRenderer } from "../../../lib/features";
import { hardwareContext } from "../pace";

/**
 * Starts the live hero board after the first paint. The static poster stays when JavaScript,
 * hardware WebGL or motion is off, or when the visitor asks to save data. three.js loads only here,
 * in its own chunk, so no other page pays for it.
 */
export interface HeroHandle {
  setActive(active: boolean): void;
  dispose(): void;
}

const motionQuery = "(prefers-reduced-motion: reduce)";

function reducedMotion() {
  return (
    matchMedia(motionQuery).matches || document.documentElement.dataset.reducedMotion === "true"
  );
}

function saveData() {
  const connection = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection;
  return connection?.saveData === true;
}

async function hasHardwareWebGL() {
  const context = hardwareContext(document.createElement("canvas"));
  if (!context) return false;
  try {
    return await fastGraphics(context);
  } finally {
    context.getExtension("WEBGL_lose_context")?.loseContext();
  }
}

/** A hidden page has slow timers, so a measurement there is wrong. */
function whenVisible(run: () => void) {
  if (!document.hidden) return run();
  document.addEventListener("visibilitychange", () => whenVisible(run), { once: true });
}

function afterFirstPaint(run: () => void) {
  const idle = () =>
    "requestIdleCallback" in window
      ? requestIdleCallback(run, { timeout: 2500 })
      : setTimeout(run, 300);
  if (document.readyState === "complete") idle();
  else addEventListener("load", idle, { once: true });
}

function start(root: HTMLElement, stage: HTMLElement) {
  void import("./scene-live")
    .then(({ startHero }) => {
      let handle: HeroHandle | null = startHero(root, stage);
      if (!handle) return;
      let onScreen = true;
      const sync = () => handle?.setActive(onScreen && !document.hidden);
      const seen = new IntersectionObserver((entries) => {
        onScreen = entries.some((entry) => entry.isIntersecting);
        sync();
      });
      // Reduced motion turned on: the live board goes, the poster (the end state) stays.
      const motion = matchMedia(motionQuery);
      const still = () => {
        if (reducedMotion()) stop();
      };
      const settings = new MutationObserver(still);
      const stop = () => {
        seen.disconnect();
        settings.disconnect();
        document.removeEventListener("visibilitychange", sync);
        motion.removeEventListener("change", still);
        handle?.dispose();
        handle = null;
      };
      seen.observe(stage);
      document.addEventListener("visibilitychange", sync);
      motion.addEventListener("change", still);
      settings.observe(document.documentElement, {
        attributes: true,
        attributeFilter: ["data-reduced-motion"],
      });
      addEventListener("pagehide", stop, { once: true });
      document.addEventListener("astro:before-swap", stop, { once: true });
    })
    .catch(() => {
      // The poster stays. The page is complete without the live board.
    });
}

export function bootHero3d(root: HTMLElement) {
  if (reducedMotion() || saveData()) return;
  const stage = root.querySelector<HTMLElement>("[data-hero-stage]");
  if (!stage) return;
  const boot = async () => {
    // The browser suite exercises the real scene on a software renderer.
    if (
      reducedMotion() ||
      (boardRenderer !== "webgl" && !(await hasHardwareWebGL().catch(() => false)))
    )
      return;
    start(root, stage);
    // A page restored from the back-forward cache starts a new scene.
    addEventListener("pageshow", (event: PageTransitionEvent) => {
      if (event.persisted && !reducedMotion()) start(root, stage);
    });
  };
  // The game is below the lessons. Leave its poster in place until it is in view.
  const visible = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return;
    visible.disconnect();
    afterFirstPaint(() => whenVisible(() => void boot()));
  });
  visible.observe(stage);
  document.addEventListener("astro:before-swap", () => visible.disconnect(), { once: true });
}
