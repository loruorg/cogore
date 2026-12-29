import { h } from "../kit/dom";
import { loop } from "../kit/motion";
import { between, bind, challenge, fields, list } from "../kit/state";
import type { LabMount } from "../lab";
import { choices, decide, type Entry, hours, order, samples, seed } from "./model";
import { chart, screen } from "./still";

export const settings = challenge(
  fields(between(seed, 1e8), list(between(0, 2), 0, order(seed).length), between(0, 63)),
  ([key, picks]) =>
    key !== seed &&
    order(key).every((incident, i) => choices(incident, key, i)[picks[i] ?? -1]?.fix),
);
export const mount: LabMount = (stage, env) => {
  let key = seed;
  const entries: Entry[] = [];
  const status = h("div", { class: "sr-only", role: "status" });
  const root = h("div");
  stage.append(root, status);
  let sweep: ((dt: number) => void) | undefined;
  const frames = env.calm ? undefined : loop(stage, env, (dt) => sweep?.(dt));
  const pause = () => {
    sweep = undefined;
    frames?.play(false);
  };
  let picks: number[] = [];
  let restored: number | undefined;
  bind(
    stage,
    settings,
    () => [key, picks, root.querySelector("input")?.valueAsNumber ?? 63],
    ([value, actions, index]) => {
      key = value;
      picks = actions;
      restored = index;
      order(key).forEach((incident, i) => {
        const pick = actions[i];
        if (pick === undefined) return;
        const action = choices(incident, key, i)[pick];
        if (action) entries.push(decide(incident, action));
      });
    },
    () => {
      const bill = hours(entries.reduce((sum, e) => sum + e.minutes, 0));
      return `${entries.filter((e) => e.fix).length} of ${entries.length} alerts fixed on the first try · ${bill} GPU h spent`;
    },
  );
  const show = (move = false) => {
    pause();
    root.innerHTML = screen(key, entries, true);
    const alert = order(key)[entries.length];
    if (move) {
      status.textContent = root.innerText;
      root.querySelector("button")?.focus({ preventScroll: true });
    }
    if (!alert) return;
    const data = samples(key, entries.length, alert);
    const control = root.querySelector("input");
    const coordinates = chart(data).frames;
    const loss = root.querySelector<HTMLElement>("[data-loss]");
    const step = root.querySelector<HTMLElement>("[data-step]");
    const cursor = root.querySelector<HTMLElement>(".lab-run-console-trace i");
    const norm = root.querySelector<HTMLElement>("[data-norm]");
    const rate = root.querySelector<HTMLElement>("[data-rate]");
    const health = root.querySelector<HTMLElement>("[data-health]");
    const nodes = root.querySelectorAll(".lab-run-console-nodes i");
    const dots = root.querySelectorAll("circle");
    if (!control || !loss || !step || !cursor || !norm || !rate || !health) return;
    let suspect = data.at(-1)?.node ?? 0;
    const inspect = () => {
      const i = control.valueAsNumber;
      const d = data[i],
        point = coordinates[i];
      if (!d || !point) return;
      cursor.style.left = `${(i / 63) * 100}%`;
      cursor.style.setProperty("--cursor-y", `${(100 * point.loss) / 128}%`);
      loss.textContent = d.loss.toFixed(3);
      step.textContent = String(d.step);
      norm.textContent = d.norm.toFixed(3);
      rate.textContent = `${(d.rate / 1e6).toFixed(2)}M`;
      dots.forEach((dot, index) => {
        dot.setAttribute("cx", String(i * 2));
        dot.setAttribute("cy", String(index === 0 ? point.norm : point.rate));
      });
      if (suspect !== d.node) {
        nodes[suspect - 1]?.removeAttribute("data-state");
        suspect = d.node;
        nodes[suspect - 1]?.setAttribute("data-state", "bad");
        health.textContent = suspect ? `Check node ${suspect}` : "128 nodes OK";
      }
      control.setAttribute(
        "aria-valuetext",
        `Step ${d.step}. Loss ${loss.textContent} nats. Gradient norm ${norm.textContent}. ${rate.textContent} tokens per second. ${health.textContent}.`,
      );
    };
    control.onpointerdown = pause;
    control.onfocus = pause;
    control.oninput = () => {
      pause();
      inspect();
    };
    if (!move && restored !== undefined) {
      control.valueAsNumber = restored;
      inspect();
      return;
    }
    inspect();
    // Replay the last 24 steps in one second. Any input takes control.
    if (frames) {
      let elapsed = 0;
      sweep = (dt) => {
        elapsed += dt;
        const index = Math.min(63, 39 + Math.floor(24 * elapsed));
        if (index !== control.valueAsNumber) {
          control.value = String(index);
          inspect();
          if (move) stage.dispatchEvent(new Event("lab:change"));
        }
        if (index === 63) queueMicrotask(pause);
      };
      frames.play(true);
    }
  };
  root.addEventListener(
    "click",
    (event) => {
      const button = event.target instanceof Element ? event.target.closest("button") : null;
      if (!button) return;
      const alert = order(key)[entries.length];
      if (alert) {
        const action = choices(alert, key, entries.length)[Number(button.dataset.pick)];
        if (!action) return;
        picks.push(Number(button.dataset.pick));
        entries.push(decide(alert, action));
      } else {
        if (button.hasAttribute("data-next")) key++;
        entries.length = 0;
        picks = [];
      }
      show(true);
    },
    { signal: env.signal },
  );
  show();
  return () => {
    pause();
    stage.replaceChildren();
  };
};
