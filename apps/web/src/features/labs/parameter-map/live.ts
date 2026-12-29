import { curve } from "../kit/curve";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import { decoder } from "./model";
import "../kit/diagram.css";
import { segments, slider } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { initial } from "./model";
import { maps, note, text } from "./still";
export const settings = challenge(
  fields(
    oneOf(2048, 3072, 4096, 6144),
    oneOf(1, 2, 4, 8),
    between(1024, 65536, 1024),
    between(0, 3),
  ),
  ([width, ratio, length]) => {
    const q = decoder({ width, ratio, length });
    return width === 6144 && (q.parts[3]?.flops ?? 0) > 0.49 * q.flops;
  },
);

export const mount: LabMount = (stage, env) => {
  const input = { ...initial };
  let selected = 3;
  bind(
    stage,
    settings,
    () => [input.width, input.ratio, input.length, selected],
    (v) => {
      [input.width, input.ratio, input.length, selected] = v;
    },
    () => {
      const { params, flops } = decoder(input);
      return `${(params / 1e9).toFixed(2)}B parameters · ${(flops / 1e9).toFixed(2)}B FLOPs per token`;
    },
  );
  const plots = h("div", { class: "lab-parameter-map-maps" });
  const values = h("div", { class: "lab-parameter-map-output", role: "status" });
  const show = () => {
    const prior = [...plots.querySelectorAll<HTMLElement>("i")].map((n) => n.style.transform);
    const focused = plots.contains(document.activeElement);
    plots.innerHTML = maps(input, selected, true);
    values.innerHTML = text(input, selected);
    if (focused)
      plots
        .querySelector<HTMLButtonElement>(`[data-part="${selected}"]`)
        ?.focus({ preventScroll: true });
    if (!env.calm && prior.length)
      plots.querySelectorAll<HTMLElement>("i").forEach((el, i) => {
        if (prior[i] !== el.style.transform)
          el.animate([{ transform: prior[i] ?? "none" }, { transform: el.style.transform }], {
            duration: 200,
            easing: "ease-out",
          });
      });
  };
  plots.onclick = (e) => {
    if (!(e.target instanceof Element)) return;
    const part = e.target.closest("button")?.dataset.part;
    if (part === undefined) return;
    selected = Number(part);
    show();
  };
  const length = slider({
    label: "Tokens",
    min: 1,
    max: 64,
    value: input.length / 1024,
    step: 1,
    text: (v) => (v * 1024).toLocaleString("en-US"),
    onInput: (v) => {
      input.length = v * 1024;
      show();
    },
  });
  const select = (key: "width" | "ratio", label: string, values: number[]) => {
    return segments({
      label,
      value: String(input[key]),
      choices: values.map((v) => ({ value: String(v), label: String(v) })),
      onInput(value) {
        input[key] = Number(value);
        refresh();
        show();
      },
    }).element;
  };
  stage.append(
    h(
      "div",
      { class: "lab-parameter-map-scene" },
      plots,
      values,
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-parameter-map-controls" },
        select("width", "Width", [2048, 3072, 4096, 6144]),
        select("ratio", "Q per K", [1, 2, 4, 8]),
      ),
      h("small", {}, note),
    ),
  );
  const refresh = curve(
    stage,
    length,
    (v) => {
      const q = decoder({ ...input, length: v * 1024 });
      return (q.parts[3]?.flops ?? 0) / q.flops;
    },
    (v) => `${(100 * v).toFixed(1)}%`,
  );
  show();
  return () => stage.replaceChildren();
};
