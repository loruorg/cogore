import { segments, slider } from "../kit/controls";
import { surface } from "../kit/diagram";
import { clamp, loop } from "../kit/motion";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { barrier } from "./model";
import { view } from "./still";
export const settings = challenge(
  fields(between(100, 200, 5), oneOf(4, 8, 16, 64, 512)),
  ([slow, nodes]) => {
    const q = barrier(nodes, slow);
    return nodes === 64 && q.mean < 130 && q.wait < 0.22;
  },
);

export const mount: LabMount = (stage, env) => {
  let slow = 175,
    nodes = 16,
    time = 0;
  let dots: SVGElement[] = [];
  bind(
    stage,
    settings,
    () => [slow, nodes],
    (v) => {
      [slow, nodes] = v;
    },
  );
  const { panel, dials, motion, stop } = surface(stage, env, ({ x }) => {
    const v = clamp(Math.round((x - 34) / 6.75) * 5, 100, 200);
    if (v !== slow) {
      slow = v;
      delay.set(v);
      draw();
    }
  });
  const draw = () => {
    panel.innerHTML = view(nodes, slow);
    dots = [...panel.querySelectorAll<SVGElement>("[data-runner]")];
    time = 0;
  };
  const delay = slider({
    label: "Rank 2",
    min: 100,
    max: 200,
    step: 5,
    value: slow,
    text: (v) => `${v} ms`,
    onInput: (v) => {
      slow = v;
      draw();
    },
  });
  const group = segments({
    label: "Ranks",
    value: String(nodes),
    choices: ["4", "8", "16", "64", "512"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      nodes = Number(v);
      draw();
    },
  });
  dials.append(delay.element, group.element);
  draw();
  if (!env.calm)
    loop(stage, motion, (dt) => {
      time = (time + dt * 82) % (slow + 90);
      dots.forEach((dot, i) => {
        const end = i === 2 ? slow : 100;
        dot.style.transform = `translateX(${Math.min(0, time - end) * 1.35}px)`;
      });
    });
  return stop;
};
