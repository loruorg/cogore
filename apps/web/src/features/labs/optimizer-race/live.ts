import { clamp, loop } from "../kit/motion";
import { drag, part } from "../kit/plot";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { initial } from "./model";
import { paths, picture, still, x, y } from "./still";
export const settings = challenge(
  fields(between(-2, 2, 0.01), between(-1, 1, 0.01), between(0.02, 0.14, 0.005)),
  ([x, y, rate]) => x < 0 && paths({ x, y }, rate).every((q) => q.final < 0.02),
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const valley = part(stage, ".lab-optimizer-race-valley");
  const panel = part(stage, "[data-picture]");
  const handle = part<HTMLButtonElement>(valley, "button");
  const rate = part<HTMLInputElement>(stage, "input");
  const reset = part<HTMLButtonElement>(stage, ".lab-optimizer-race-tools button");
  const value = part(stage, "label b");
  const start = { ...initial };
  bind(
    stage,
    settings,
    () => [start.x, start.y, rate.valueAsNumber],
    (v) => {
      [start.x, start.y, rate.valueAsNumber] = v;
    },
    () =>
      `At rate ${rate.value}, SGD ${runs[0]?.stopped ? "stops early" : `ends with loss ${runs[0]?.final.toFixed(4)}`}.`,
  );
  let runs = paths(start, rate.valueAsNumber);
  let runners = panel.querySelectorAll<SVGElement>("[data-runner]");
  let elapsed = 0;
  // Follow the recorded iterates. Keep the complete paths visible, including when motion is off.
  const frames = env.calm
    ? undefined
    : loop(stage, env, (dt) => {
        elapsed += dt;
        const t = Math.min(60, elapsed * 30);
        runners.forEach((runner, i) => {
          const path = runs[i]?.path;
          const a = path?.[Math.floor(t)];
          const b = path?.[Math.ceil(t)] ?? a;
          if (!a || !b || t === 60) {
            runner.style.opacity = "0";
            return;
          }
          const f = t - Math.floor(t);
          runner.style.transform = `translate(${x(a.x + f * (b.x - a.x))}px, ${y(a.y + f * (b.y - a.y))}px)`;
        });
        if (t === 60) queueMicrotask(() => frames?.play(false));
      });
  function draw() {
    handle.style.left = `${x(start.x) / 3.2}%`;
    handle.style.top = `${y(start.y)}px`;
    handle.setAttribute(
      "aria-label",
      `Start at ${start.x.toFixed(2)}, ${start.y.toFixed(2)}. Tap to switch sides or use arrow keys.`,
    );
    value.textContent = rate.valueAsNumber.toFixed(3);
    runs = paths(start, rate.valueAsNumber);
    panel.innerHTML = picture(runs);
    if (frames) {
      elapsed = 0;
      const svg = panel.querySelector("svg");
      svg?.insertAdjacentHTML(
        "beforeend",
        `<g stroke="var(--mask-raised)" stroke-width="1.5" fill="var(--silk)"><circle data-runner r="5"/><rect data-runner x="-5" y="-5" width="10" height="10"/><path data-runner d="M0 -6L6 0L0 6L-6 0Z"/></g>`,
      );
      runners = panel.querySelectorAll<SVGElement>("[data-runner]");
      frames.once();
      frames.play(true);
    }
  }
  function set(a: number, b: number) {
    start.x = clamp(Math.round(100 * a) / 100, -2, 2);
    start.y = clamp(Math.round(100 * b) / 100, -1, 1);
    draw();
  }
  handle.disabled = false;
  rate.disabled = false;
  reset.disabled = false;
  const switchSide = () => set(-start.x || initial.x, start.y);
  handle.onclick = (e) => {
    if (!e.detail) switchSide();
  };
  handle.onkeydown = (e) => {
    if (!e.key.startsWith("Arrow")) return;
    e.preventDefault();
    set(
      start.x + (Number(e.key === "ArrowRight") - Number(e.key === "ArrowLeft")) * 0.05,
      start.y + (Number(e.key === "ArrowUp") - Number(e.key === "ArrowDown")) * 0.05,
    );
  };
  let tapped = false;
  valley.onpointerup = () => {
    if (tapped) switchSide();
    tapped = false;
  };
  valley.onpointercancel = () => {
    tapped = false;
  };
  drag(valley, env, (a, b, target) => {
    if (!target.closest("svg,button")) return;
    tapped = target === handle;
    const move = (u: number, v: number) => {
      tapped = false;
      set((u * 320 - 160) / 67, (110 - v * valley.clientHeight) / 86);
    };
    if (!tapped) move(a, b);
    return move;
  });
  rate.oninput = draw;
  reset.onclick = () => {
    Object.assign(start, initial);
    rate.value = "0.11";
    draw();
  };
  draw();
  return () => {
    frames?.play(false);
    stage.replaceChildren();
  };
};
