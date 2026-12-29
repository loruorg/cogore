import { segments } from "../kit/controls";
import { surface } from "../kit/diagram";
import { clamp, loop } from "../kit/motion";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { type Mode, schedule } from "./model";
import { sx, view } from "./still";
export const settings = challenge(
  fields(between(4, 16, 4), oneOf("flush", "alternate", "split")),
  ([count, mode]) => {
    const q = schedule(count, mode);
    return count === 16 && q.idle < 0.1 && q.peak <= 6;
  },
);

export const mount: LabMount = (stage, env) => {
  let count = 8,
    mode: Mode = "flush",
    time = 0,
    ms = 0;
  let cursor: SVGElement | null = null;
  bind(
    stage,
    settings,
    () => [count, mode],
    (v) => {
      [count, mode] = v;
    },
  );
  const { panel, dials, motion, stop } = surface(stage, env, ({ x }) => {
    const overhead = mode === "split" ? 6 : 12;
    const n = 4 * clamp(Math.round(((x - 42) / sx - overhead) / 16), 1, 4);
    if (n !== count) {
      count = n;
      batch.set(String(n));
      draw();
    }
  });
  const draw = () => {
    panel.innerHTML = view(count, mode);
    cursor = panel.querySelector("[data-time]");
    ms = schedule(count, mode).ms;
    time = 0;
    if (env.calm && cursor) cursor.style.opacity = "0";
  };
  const batch = segments({
    label: "Microbatches",
    value: String(count),
    choices: ["4", "8", "12", "16"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      count = Number(v);
      draw();
    },
  });
  const order = segments<Mode>({
    label: "Schedule",
    value: mode,
    choices: [
      { label: "All first", value: "flush" },
      { label: "1F1B", value: "alternate" },
      { label: "Interleave", value: "split" },
    ],
    onInput: (v) => {
      mode = v;
      draw();
    },
  });
  dials.append(batch.element, order.element);
  draw();
  if (!env.calm)
    loop(stage, motion, (dt) => {
      time = (time + dt * 14) % ms;
      if (cursor) cursor.style.transform = `translateX(${time * sx}px)`;
    });
  return stop;
};
