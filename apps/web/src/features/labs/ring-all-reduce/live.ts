import { slider } from "../kit/controls";
import { curve } from "../kit/curve";
import { surface } from "../kit/diagram";
import { clamp, loop } from "../kit/motion";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { chunk, costs } from "./model";
import { ranks, size, view } from "./still";

export const settings = challenge(fields(between(0, 6), between(0, 18)), ([, power]) => {
  const faster = (p: number) => {
    const q = costs(1024 * 2 ** p);
    return q.ring * 2 < q.tree;
  };
  return faster(power) && !faster(power - 1);
});

export const mount: LabMount = (stage, env) => {
  let step = env.calm ? 6 : 1,
    power = 6,
    angle = 0,
    time = 0,
    play = !env.calm;
  let packet: SVGElement | null = null;
  bind(
    stage,
    settings,
    () => [step, power],
    (v) => {
      [step, power] = v;
      play = false;
    },
  );
  const { panel, dials, motion, stop } = surface(stage, env, ({ x, y }, _, down) => {
    const next = (Math.atan2((x - 160) / 112, (98 - y) / 69) * 2) / Math.PI;
    if (down) angle = next;
    if (Math.hypot(x - 160, y - 98) < 32) return;
    const offset = next - Math.round(angle);
    const n = (Math.round(next) + 4) % 4;
    const pick = down
      ? step >= 4 && step < 6 && n <= 2
        ? n + 4
        : n
      : clamp(step + Math.round(offset - 4 * Math.round(offset / 4)), 0, 6);
    if (down || pick !== step) {
      angle = next;
      setStep(pick);
    }
  });
  let frames: ReturnType<typeof loop> | undefined;
  const draw = (resume = true) => {
    panel.innerHTML = view(step, power);
    packet = panel.querySelector("[data-packet]");
    time = 0;
    if (resume) frames?.play(true);
  };
  const setStep = (s: number) => {
    play = false;
    step = s;
    round.set(s);
    draw();
  };
  const round = slider({
    label: "Ring step",
    min: 0,
    max: 6,
    step: 1,
    value: step,
    text: (v) => `${v} of 6`,
    onInput: setStep,
  });
  const buffer = slider({
    label: "Buffer size",
    min: 0,
    max: 18,
    step: 1,
    value: power,
    text: size,
    onInput: (v) => {
      power = v;
      play = false;
      draw();
    },
  });
  dials.append(round.element);
  curve(
    stage,
    buffer,
    (v) => {
      const q = costs(1024 * 2 ** v);
      return q.tree / q.ring;
    },
    (v) => `${v.toFixed(2)}×`,
  );
  draw();
  if (!env.calm)
    frames = loop(panel, motion, (dt) => {
      time += dt;
      if (time > 1.6 && play && step < 6) {
        round.set(++step);
        draw(false);
        stage.dispatchEvent(new Event("lab:change"));
      }
      if (!packet || time > 1.6) {
        frames?.play(false);
        return;
      }
      const { from, rank } = chunk(step);
      const a = ranks[from],
        b = ranks[rank];
      const f = 0.25 + 0.5 * Math.min(1, time / 1.6);
      if (a && b)
        packet.style.transform = `translate(${a.x + (b.x - a.x) * f}px,${a.y + (b.y - a.y) * f}px)`;
    });
  return stop;
};
