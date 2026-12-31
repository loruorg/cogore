import { reducedMotion } from "../../state/motion";

/** Progress and value pairs of a counting number: `0:0 0.6:570 1:570`. */
export function readKeys(source: string): [at: number, value: number][] {
  return source
    .trim()
    .split(/\s+/)
    .map((pair) => {
      const [at, value] = pair.split(":").map(Number);
      if (at === undefined || value === undefined || Number.isNaN(at + value))
        throw new Error(`An explainer number needs "progress:value" pairs: ${source}`);
      return [at, value];
    });
}

export function valueAt(keys: readonly [at: number, value: number][], progress: number): number {
  const next = keys.findIndex(([at]) => at >= progress);
  if (next === 0) return keys[0]?.[1] ?? 0;
  const right = keys[next];
  const left = keys[(next < 0 ? keys.length : next) - 1];
  if (!left || !right) return left?.[1] ?? 0;
  return left[1] + ((right[1] - left[1]) * (progress - left[0])) / (right[0] - left[0]);
}

/** English digits, a true minus sign and no minus before a zero. */
export const showNumber = (value: number, digits: number) =>
  value
    .toLocaleString("en", {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
      signDisplay: "negative",
    })
    .replace("-", "\u2212");

/** The end of the loop fades out, so the slider stops before it. */
const last = 960;

function start(figure: HTMLElement): (seen: boolean) => void {
  const art = figure.querySelector<SVGSVGElement>(".explain-art");
  const bar = figure.querySelector<HTMLElement>("[data-explain-bar]");
  const time = figure.querySelector<HTMLInputElement>("[data-explain-time]");
  const button = figure.querySelector<HTMLButtonElement>("[data-explain-play]");
  if (!art || !bar || !time || !button) return () => {};

  const numbers = [...art.querySelectorAll<SVGElement>("[data-keys]")].map((text) => ({
    text,
    keys: readKeys(text.dataset.keys ?? ""),
    digits: Number(text.dataset.digits ?? 0),
    unit: text.dataset.unit ?? "",
  }));
  figure.dataset.live = "";
  // A transition of a site rule is no part of the clock.
  const motions = art
    .getAnimations({ subtree: true })
    .filter((motion) => motion instanceof CSSAnimation);
  const clock = motions[0];
  const length = Number(clock?.effect?.getComputedTiming().duration ?? 0);
  if (!clock || !length) return () => {};
  bar.hidden = false;

  const draw = (progress: number) => {
    time.value = String(Math.min(last, Math.round(progress * 1000)));
    figure.style.setProperty("--at", String(Math.min(1, (progress * 1000) / last)));
    for (const { text, keys, digits, unit } of numbers)
      text.textContent = showNumber(valueAt(keys, progress), digits) + unit;
  };
  const seek = (progress: number) => {
    for (const motion of motions) motion.currentTime = progress * length;
    draw(progress);
  };

  // The learner's own choice wins over the scroll position.
  let wanted = !reducedMotion.value;
  let visible = false;
  let frame = 0;
  const tick = () => {
    draw((Number(clock.currentTime ?? 0) % length) / length);
    frame = requestAnimationFrame(tick);
  };
  const apply = () => {
    const running = wanted && visible;
    cancelAnimationFrame(frame);
    for (const motion of motions) running ? motion.play() : motion.pause();
    if (running) frame = requestAnimationFrame(tick);
    figure.dataset.state = wanted ? "run" : "pause";
    button.setAttribute("aria-label", (wanted ? button.dataset.pause : button.dataset.run) ?? "");
  };
  button.addEventListener("click", () => {
    wanted = !wanted;
    if (wanted && Number(time.value) >= last) seek(0);
    apply();
  });
  time.addEventListener("input", () => {
    wanted = false;
    apply();
    seek(Number(time.value) / 1000);
  });
  // Reduced motion opens on the result. The slider still moves the picture by hand.
  seek(wanted ? 0 : last / 1000);
  apply();
  return (seen) => {
    if (seen === visible) return;
    visible = seen;
    apply();
  };
}

/** Starts each graphic when it comes near the screen and stops its clock when it leaves. */
export function startExplainers(root: ParentNode): void {
  const running = new WeakMap<Element, (seen: boolean) => void>();
  const watch = new IntersectionObserver(
    (entries) => {
      for (const { target, isIntersecting } of entries) {
        if (!(target instanceof HTMLElement)) continue;
        if (!running.has(target)) {
          if (!isIntersecting) continue;
          running.set(target, start(target));
        }
        running.get(target)?.(isIntersecting);
      }
    },
    { threshold: 0.35 },
  );
  for (const figure of root.querySelectorAll("[data-explain]")) watch.observe(figure);
}
