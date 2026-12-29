import { between, bind, challenge, fields, flag, list } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { causal, inspect, target } from "./model";
import { grid, label, legend, status, symbol } from "./still";
export const settings = challenge(fields(list(flag, 25), between(0, 24)), ([mask]) => {
  const q = inspect(mask, 3);
  return q.seen === 3 && q.leaks === 1 && q.errors === 1;
});

export const mount: LabMount = (stage, env) => {
  let inspected = 10;
  let mask = [...causal];
  bind(
    stage,
    settings,
    () => [mask, inspected],
    (v) => {
      [mask, inspected] = v;
    },
  );
  const area = h("div");
  area.innerHTML = grid(mask, true);
  const report = h("div", { role: "status", class: "lab-mask-builder-report" });
  const cells = Array.from(area.querySelectorAll("button"));
  const show = (i: number) => {
    inspected = i;
    cells.forEach((button, index) => {
      button.dataset.sound = mask[index] ? "connect" : "cut";
      button.textContent = symbol(mask, index);
      button.setAttribute("aria-label", label(mask, index));
      button.setAttribute("aria-pressed", String(mask[index]));
      button.dataset.state = target[index] === mask[index] ? "" : "bad";
    });
    const same = Object.entries(presets).find(([, values]) =>
      values.every((v, n) => v === mask[n]),
    );
    preset.set(same?.[0] ?? "");
    report.innerHTML = status(mask, i);
  };
  const paint = (i: number, value: boolean) => {
    mask[i] = value;
    show(i);
    if (!env.calm)
      cells[i]?.animate([{ transform: "scale(.88)" }, { transform: "none" }], { duration: 160 });
  };
  let value = false;
  area.onpointerdown = (e) => {
    if (!(e.target instanceof HTMLButtonElement)) return;
    const i = Number(e.target.dataset.cell);
    value = !mask[i];
    area.setPointerCapture(e.pointerId);
    paint(i, value);
  };
  area.onpointermove = (e) => {
    if (!area.hasPointerCapture(e.pointerId)) return;
    const cell = document.elementFromPoint(e.clientX, e.clientY);
    if (!(cell instanceof HTMLButtonElement) || !area.contains(cell)) return;
    const i = Number(cell.dataset.cell);
    if (mask[i] !== value) paint(i, value);
  };
  cells.forEach((button, i) => {
    button.onclick = (e) => {
      if (e.detail === 0) paint(i, !mask[i]);
    };
  });
  const presets = { "Causal only": causal, "Block all": mask.map(() => false), Packed: target };
  const preset = segments({
    label: "Mask",
    value: "Causal only",
    choices: Object.keys(presets).map((value) => ({ label: value, value })),
    onInput(value) {
      mask.splice(0, mask.length, ...presets[value as keyof typeof presets]);
      show(inspected);
    },
  });
  stage.append(
    h(
      "div",
      { class: "lab-mask-builder-scene" },
      h("small", {}, legend),
      area,
      report,
      h("div", { "data-diagram-dials": "", class: "lab-mask-builder-tools" }, preset.element),
    ),
  );
  show(inspected);
  return () => stage.replaceChildren();
};
