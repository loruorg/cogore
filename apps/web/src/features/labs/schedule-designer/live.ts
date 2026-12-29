import { controls, segments, slider } from "../kit/controls";
import { clamp } from "../kit/motion";
import { drag, part } from "../kit/plot";
import { predict } from "../kit/predict";
import { between, bind, challenge, checked, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, train } from "./model";
import { picture, still, x, y } from "./still";

export const settings = challenge(
  checked(
    fields(between(4, 40), between(20, 96), between(0.03, 0.28, 0.01), flag),
    ([warmup, decay]) => decay >= warmup + 16,
  ),
  ([warmup, decay, peak, cosine]) => !cosine && train({ warmup, decay, peak, cosine }).loss < 0.009,
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const chart = part(stage, ".lab-schedule-designer-chart");
  const panel = part(stage, "[data-picture]");
  const handles = [...chart.querySelectorAll("button")];

  const state = { ...initial };
  bind(
    stage,
    settings,
    () => [state.warmup, state.decay, state.peak, state.cosine],
    (v) => {
      [state.warmup, state.decay, state.peak, state.cosine] = v;
    },
    () => {
      const run = train(state);
      return run.stopped
        ? `Loss exceeds 100 at step ${run.losses.length - 1}.`
        : `At peak rate ${state.peak}, final loss is ${run.loss.toFixed(4)}.`;
    },
  );
  const keys = ["warmup", "decay"] as const;
  const peak = slider({
    label: "Peak rate",
    min: 0.03,
    max: 0.28,
    step: 0.01,
    value: state.peak,
    text: (v) => v.toFixed(2),
    onInput: (v) => set(0, state.warmup, v),
  });
  const decay = slider({
    label: "Start decay",
    min: 20,
    max: 96,
    step: 1,
    value: state.decay,
    text: (v) => `Step ${v}`,
    onInput: (v) => set(1, v, state.peak),
  });
  chart.after(controls(peak.element, decay.element));
  const draw = () => {
    peak.set(state.peak);
    decay.set(state.decay);
    panel.innerHTML = picture(state);
    handles.forEach((button, i) => {
      const step = state[keys[i] ?? "warmup"];
      button.style.top = `${y(state.peak)}px`;
      button.style.left = `${x(step) / 3.2}%`;
      button.setAttribute(
        "aria-label",
        `${i ? "Start decay" : "End warmup"} at step ${step}. Peak ${state.peak.toFixed(2)}. Use arrows to move.`,
      );
    });
  };
  function set(i: number, step: number, peak: number) {
    if (i === 0) state.warmup = clamp(Math.round(step), 4, Math.min(40, state.decay - 16));
    else state.decay = clamp(Math.round(step), Math.max(20, state.warmup + 16), 96);
    state.peak = clamp(Math.round(peak * 100), 3, 28) / 100;
    draw();
  }
  handles.forEach((button, i) => {
    button.disabled = false;
    button.onclick = (e) => {
      if (!e.detail) set(i, state[keys[i] ?? "warmup"] - 4, state.peak);
    };
    button.onkeydown = (e) => {
      if (!e.key.startsWith("Arrow")) return;
      e.preventDefault();
      set(
        i,
        state[keys[i] ?? "warmup"] + Number(e.key === "ArrowRight") - Number(e.key === "ArrowLeft"),
        state.peak + (Number(e.key === "ArrowUp") - Number(e.key === "ArrowDown")) * 0.01,
      );
    };
  });
  drag(chart, env, (u, v, target) => {
    if (v * chart.clientHeight > 150) return;
    const step = (320 * u - 12) / 2.96;
    const i =
      target instanceof HTMLButtonElement
        ? handles.indexOf(target)
        : Number(step > (state.warmup + state.decay) / 2);
    if (i < 0) return;
    const move = (a: number, b: number) =>
      set(i, (320 * a - 12) / 2.96, (144 - chart.clientHeight * b) / 420);
    if (target instanceof HTMLButtonElement) set(i, state[keys[i] ?? "warmup"] - 4, state.peak);
    else move(u, v);
    return move;
  });
  const curve = segments({
    label: "Decay shape",
    choices: ["Cosine", "Linear"].map((value) => ({ label: value, value })),
    value: state.cosine ? "Cosine" : "Linear",
    onInput: (value) => {
      state.cosine = value === "Cosine";
      draw();
      if (!env.calm)
        panel
          .querySelector("svg:last-of-type path:last-child")
          ?.animate([{ opacity: 0.4 }, { opacity: 1 }], 250);
    },
  });
  part(stage, ".lab-segments").replaceWith(curve.element);
  const reset = part<HTMLButtonElement>(stage, "[data-plot-action]");
  reset.disabled = false;
  reset.onclick = () => {
    Object.assign(state, initial);
    curve.set("Cosine");
    draw();
  };
  draw();
  predict(
    stage,
    peak.element,
    0.28,
    "At a peak rate of 0.28, when does training stop?",
    ["Step 8", "Step 16", "Step 100"],
    () => `Step ${train(state).losses.length - 1}`,
  );
  return () => stage.replaceChildren();
};
