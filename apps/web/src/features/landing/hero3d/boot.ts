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

function hasHardwareWebGL() {
  try {
    const context = hardwareContext(document.createElement("canvas"));
    context?.getExtension("WEBGL_lose_context")?.loseContext();
    return Boolean(context);
  } catch {
    return false;
  }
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
  afterFirstPaint(() => {
    if (reducedMotion() || !hasHardwareWebGL()) return;
    start(root, stage);
    // A page restored from the back-forward cache starts a new scene.
    addEventListener("pageshow", (event: PageTransitionEvent) => {
      if (event.persisted && !reducedMotion()) start(root, stage);
    });
  });
}
