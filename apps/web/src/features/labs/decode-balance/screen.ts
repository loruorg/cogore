import { readouts, segments, slider } from "../kit/controls";
import { h } from "../kit/dom";
import { loop } from "../kit/motion";
import { outcome, part } from "../kit/plot";
import { redraw } from "../kit/redraw";
import type { LabEnv } from "../lab";
import { frame, type Panel, type Picture } from "./panel";

/** The controls and the pointer target stay in place when the picture changes. */
export function screen(
  stage: HTMLElement,
  env: LabEnv,
  panel: Panel,
  draw: () => Picture,
  input: (index: number, value: number) => void,
  action: (index: number) => void,
) {
  const life = new AbortController();
  const signal = life.signal;
  env.signal.addEventListener("abort", () => life.abort(), { signal });
  stage.innerHTML = frame(panel);
  const scene = part(stage, "[data-scene]");
  const stats = readouts(panel.labels);
  part(stage, "[data-stats]").append(stats.element);
  const feedback = part(stage, "[data-feedback]");
  const controls = part(stage, "[data-plot-controls]");
  const dials = panel.dials.map((d, i) => {
    const change = (v: number) => {
      stop();
      input(i, v);
      paint();
    };
    if ("choices" in d) {
      const s = segments({
        label: d.label,
        choices: d.choices.map((label, j) => ({ label, value: String(j) })),
        value: String(d.value),
        onInput: (v) => change(Number(v)),
      });
      controls.append(s.element);
      return (n: number) => s.set(String(n));
    }
    const s = slider({ ...d, onInput: change });
    controls.append(s.element);
    return s.set;
  });
  const buttons = panel.actions.map((name, i) =>
    h(
      "button",
      {
        type: "button",
        "data-plot-action": true,
        onclick: () => {
          stop();
          action(i);
          paint();
        },
      },
      name,
    ),
  );
  controls.append(h("div", { "data-actions": true }, ...buttons));
  function paint(announce = true) {
    const { art, values, pass, hint } = draw();
    const active = document.activeElement;
    const focus =
      active instanceof HTMLElement && scene.contains(active) ? active.dataset.pick : undefined;
    redraw(scene, art, env);
    if (focus)
      scene.querySelector<HTMLElement>(`[data-pick="${focus}"]`)?.focus({ preventScroll: true });
    stats.show(...values);
    feedback.innerHTML = outcome(pass, hint);
    if (announce)
      stats.say(`${panel.labels.map((name, i) => `${name} ${values[i]}`).join(". ")}. ${hint}`);
  }
  let running: AbortController | undefined;
  function stop() {
    running?.abort();
    running = undefined;
  }
  function run(count: number, period: number, step: () => void) {
    stop();
    if (env.calm) {
      for (let i = 0; i < count; i++) step();
      paint();
      return;
    }
    running = new AbortController();
    let elapsed = 0;
    const player = loop(
      scene,
      {
        get calm() {
          return env.calm;
        },
        signal: running.signal,
      },
      (dt) => {
        if (env.calm) {
          while (count > 0) {
            step();
            count--;
          }
          paint();
          stop();
          stage.dispatchEvent(new Event("lab:result"));
          return;
        }
        elapsed += dt;
        if (elapsed < period) return;
        elapsed -= period;
        step();
        paint(--count === 0);
        stage.dispatchEvent(new Event(count ? "lab:change" : "lab:result"));
        if (!count)
          queueMicrotask(() => {
            player.play(false);
            stop();
          });
      },
    );
  }
  signal.addEventListener("abort", stop);
  paint(false);
  return {
    scene,
    signal,
    paint,
    stop,
    run,
    set: (i: number, n: number) => dials[i]?.(n),
    close: () => {
      life.abort();
      stage.replaceChildren();
    },
  };
}
