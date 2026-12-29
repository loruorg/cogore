import { button } from "../kit/controls";
import { grip, instrument } from "../kit/gauge";
import { loop } from "../kit/motion";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, jobs, schedule } from "./model";
import { columns, draw } from "./still";

export const settings = challenge(fields(between(2, 12), flag), ([length]) => {
  const work = jobs(length);
  const flow = schedule(work, true);
  return schedule(work, false).steps - flow.steps === 7 && flow.usage > 0.94;
});

export const mount: LabMount = (stage, env) => {
  let playing = true;
  let length = initial;
  bind(
    stage,
    settings,
    () => [length, playing],
    (v) => {
      [length, playing] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(length));
  const handles = [0, 1].map((i) => {
    const input = grip(
      `Job A tokens, ${i ? "continuous" : "static"} batch`,
      2,
      12,
      1,
      length,
      (n) => {
        length = n;
        for (const handle of handles) handle.value = String(n);
        ui.update();
        cursors = ui.picture.querySelectorAll<HTMLElement>("[data-cursor]");
        steps = schedule(jobs(n), false).steps;
        clock.once();
      },
    );
    input.className = "lab-batch-scheduler-handle";
    input.style.top = `${26 + 134 * i}px`;
    return input;
  });
  ui.panel.append(...handles);
  let steps = schedule(jobs(length), false).steps;
  let cursors = ui.picture.querySelectorAll<HTMLElement>("[data-cursor]");
  const clock = loop(ui.picture, env, (_, time) => {
    if (env.calm) return;
    const x = (Math.min(steps, (time * 3) % (steps + 2)) / columns) * 100;
    for (const cursor of cursors) cursor.style.transform = `translateX(${x}%)`;
  });
  clock.play(playing);
  const pause = button(playing ? "Pause" : "Play", () => {
    playing = !playing;
    clock.play(playing);
    pause.textContent = playing ? "Pause" : "Play";
  });
  pause.className = "lab-batch-scheduler-pause";
  if (!env.calm) stage.append(pause);
  else stage.insertAdjacentHTML("beforeend", "<p>The stripes show idle slots.</p>");
  predict(
    stage,
    handles[0] ?? stage,
    12,
    "Job A takes 12 steps. Which batch finishes first?",
    ["Static", "Continuous", "Tie"],
    () => {
      const fixed = schedule(jobs(length), false).steps,
        rolling = schedule(jobs(length), true).steps;
      return fixed === rolling ? "Tie" : fixed < rolling ? "Static" : "Continuous";
    },
  );
  return () => {
    clock.play(false);
    ui.stop();
  };
};
