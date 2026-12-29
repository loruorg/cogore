import { outcome, stillSegments } from "../kit/plot";

export type Dial = { label: string; value: number } & (
  | { choices: string[] }
  | { min: number; max: number; step: number; text: (n: number) => string }
);
export type Panel = {
  id: string;
  labels: string[];
  dials: Dial[];
  actions: string[];
  note?: string;
};
export type Picture = { art: string; values: string[]; pass: boolean; hint: string };

export function choice(label: string, choices: string[], value = 0) {
  return { label, choices, value };
}
export function range(
  label: string,
  value: number,
  min: number,
  max: number,
  text: (v: number) => string = String,
  step = 1,
) {
  return { label, value, min, max, step, text };
}
function action(name: string) {
  return `<button type="button" disabled data-plot-action>${name}</button>`;
}
export function frame(panel: Panel, art = "", stats = "", feedback = "", controls = "") {
  return `<div class="lab-${panel.id}-panel" data-study-panel>
  <div data-scene>${art}</div><div data-stats>${stats}</div><div data-feedback>${feedback}</div>
  <div data-plot-controls>${controls}</div>${panel.note ? `<p data-foot>${panel.note}</p>` : ""}</div>`;
}
function disabled(d: Dial) {
  if ("choices" in d) return stillSegments(d.label, d.choices, d.choices[d.value] ?? "");
  return `<div class="lab-slider"><span>${d.label}</span><output class="lab-value">${d.text(d.value)}</output>
  <input disabled aria-label="${d.label}" type="range" min="${d.min}" max="${d.max}" step="${d.step}" value="${d.value}" style="--fill:${(d.value - d.min) / (d.max - d.min)}"></div>`;
}
// Only fixed labels and numbers from the lab model enter this markup.
export function print(panel: Panel, picture: Picture) {
  const stats = panel.labels
    .map((name, i) => `<div><dt>${name}</dt><dd>${picture.values[i]}</dd></div>`)
    .join("");
  return frame(
    panel,
    picture.art,
    `<div class="lab-readouts"><dl>${stats}</dl></div>`,
    outcome(picture.pass, picture.hint),
    `${panel.dials.map(disabled).join("")}<div data-actions>${panel.actions.map(action).join("")}</div>`,
  );
}
