import { fill } from "../../lib/fill";
import { reducedMotion } from "../../state/motion";
import { mountCompanion } from "../companion";
import { type Point, scoreText } from "./game";
import { referenceLoss } from "./graph";
import { highlight, type Sample } from "./vocabulary";

/** One text of the recorded run (example.json) and the share of the budget where it came. */
export type Frame = Sample & { at: number };

/** The loop in milliseconds: the first noise, the run, the result, then the curve fades. */
const lead = 450;
const run = 4900;
const hold = 2350;
const fade = 300;
const loop = lead + run + hold + fade;

/** The first updates change the most, so the recording spends more time on them. */
export const progressAt = (ms: number) => Math.min(1, Math.max(0, (ms - lead) / run)) ** 1.7;

/** Where the pen is at a time of the loop, as shares of the chart from its upper left corner. */
function penAt(curve: Point[], top: number, ms: number) {
  const x = progressAt(ms);
  return { x, y: (top - (referenceLoss(curve, x) ?? 1)) / (top - 1) };
}

/** The moments that draw the curve: close together while the pen moves, none while it rests. */
const moments = [
  0,
  200,
  ...Array.from({ length: 72 }, (_, step) => lead + (run * step) / 71),
  loop - fade,
  loop,
];

/**
 * Plays the recording of the default run at rest. The page has the result of that run as its still,
 * so reduced motion and a page without this script show the same end.
 *
 * The curve appears in a window whose lower right corner is the pen: the window moves, and the ink
 * inside it moves back. Both are plain transforms, so the browser plays them without this script,
 * which only changes the words and the number.
 */
export function startReplay(root: HTMLElement) {
  const part = <T extends Element = HTMLElement>(name: string) => {
    const found = root.querySelector<T>(`[data-${name}]`);
    if (!found) throw new Error(`The training picture has no part data-${name}`);
    return found;
  };
  const chart = part<SVGSVGElement>("chart");
  const pen = part("pen");
  const view = part("view");
  const ink = part("ink");
  const bubble = part("sample");
  const count = part("count");
  const value = part("value");
  const words = JSON.parse(root.dataset.words ?? "{}") as Record<string, string>;
  const frames = JSON.parse(root.dataset.frames ?? "[]") as Frame[];
  const path = part("guide").getAttribute("d") ?? "";
  const { height } = chart.viewBox.baseVal;
  const top = Number(part("max").textContent);
  const curve = [...path.matchAll(/([\d.]+) ([\d.]+)/g)].map(
    ([, x, y]): Point => [Number(x) / 1000, top - (Number(y) * (top - 1)) / height],
  );
  const jay = mountCompanion(part("bird"), { size: 160 });

  let shown: Frame | undefined;
  const say = (frame: Frame | undefined) => {
    if (!frame || frame === shown) return;
    shown = frame;
    highlight(bubble, frame);
    count.textContent =
      frame.count === 1
        ? (words["train.knowsOne"] ?? "")
        : fill(words["train.knows"] ?? "", { count: frame.count });
  };
  const tell = (ms: number) => {
    const x = progressAt(ms);
    value.textContent = scoreText(referenceLoss(curve, x) ?? 0);
    say(frames.findLast(({ at }) => at <= x));
  };

  const percent = (share: number) => `${(100 * share).toFixed(3)}%`;
  const play = (part: HTMLElement, place: (x: number, y: number) => string) =>
    part.animate(
      moments.map((ms) => {
        const { x, y } = penAt(curve, top, ms);
        return {
          offset: ms / loop,
          transform: place(x, y),
          opacity: part === ink || (ms > 0 && ms < loop) ? 1 : 0,
        };
      }),
      { duration: loop, iterations: Number.POSITIVE_INFINITY },
    );
  /** The window is larger than the chart by its frame at the left and at the top (stage.css). */
  const back = (share: number) => `(100% - var(--frame)) * ${(share - 1).toFixed(5)}`;
  /** The thick line goes a little below the pen. The dot covers what this shows too early. */
  const below = "8px";
  let motions: Animation[] = [];
  let timer = 0;
  let visible = false;
  let over = false;

  const follow = () => {
    const ms = Number(motions[0]?.currentTime ?? 0) % loop;
    const before = shown;
    tell(ms);
    if (shown !== before) {
      if (shown === frames.at(-1)) jay.play("right");
      else jay.blink();
    }
    // Nothing changes while the result stands.
    timer = window.setTimeout(follow, ms < lead + run ? 100 : loop - ms);
  };
  const rest = () => {
    clearTimeout(timer);
    for (const motion of motions) motion.cancel();
    motions = [];
    delete root.dataset.recording;
  };
  const apply = () => {
    clearTimeout(timer);
    if (over) return;
    if (reducedMotion.value) {
      rest();
      tell(loop);
      return;
    }
    if (!visible) {
      for (const motion of motions) motion.pause();
      return;
    }
    if (motions.length) for (const motion of motions) motion.play();
    else {
      root.dataset.recording = "";
      motions = [
        play(view, (x, y) => `translate(calc(${back(x)}), calc(${back(y)} + ${below}))`),
        play(ink, (x, y) => `translate(${percent(1 - x)}, calc(${percent(1 - y)} - ${below}))`),
        play(pen, (x, y) => `translate(${percent(x)}, ${percent(y)})`),
      ];
      // The visitor sees the result of the page first, then the recording from its start.
      for (const motion of motions) motion.currentTime = loop - fade - 900;
    }
    follow();
  };
  const watch = new IntersectionObserver(
    ([entry]) => {
      visible = entry?.isIntersecting ?? false;
      apply();
    },
    { threshold: 0.2 },
  );
  watch.observe(root);
  const release = reducedMotion.subscribe(apply);

  return {
    jay,
    /** The live run starts where the recording did: the text of a model that knows nothing. */
    stop() {
      if (over) return;
      over = true;
      rest();
      watch.disconnect();
      release();
      say(frames[0]);
      value.textContent = "…";
      root.dataset.phase = "live";
    },
  };
}
