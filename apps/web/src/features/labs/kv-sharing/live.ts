import { curve } from "../kit/curve";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments, slider } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { budget, cache, modes } from "./model";
import { diagram, initial, note } from "./still";
export const settings = challenge(
  fields(oneOf(...modes), between(8192, 131072, 8192), oneOf(2, 4, 8, 16)),
  ([mode, tokens, group]) =>
    mode === "GQA" && tokens >= 65536 && cache(mode, tokens, group).bytes === budget,
);

export const mount: LabMount = (stage, env) => {
  const state = { ...initial };
  bind(
    stage,
    settings,
    () => [state.mode, state.tokens, state.group],
    (v) => {
      [state.mode, state.tokens, state.group] = v;
    },
  );
  const out = h("div", { class: "lab-kv-sharing-output", role: "status" });
  const options = segments({
    label: "Attention",
    value: state.mode,
    choices: modes.map((value) => ({ value, label: value })),
    onInput(value) {
      state.mode = value;
      show();
    },
  });
  const group = segments({
    label: "GQA pairs",
    value: String(state.group),
    choices: ["2", "4", "8", "16"].map((value) => ({ value, label: value })),
    onInput(value) {
      state.group = Number(value);
      state.mode = "GQA";
      options.set("GQA");
      show();
    },
  });
  const length = slider({
    label: "Tokens",
    min: 8192,
    max: 131072,
    step: 8192,
    value: state.tokens,
    text: (v) => v.toLocaleString("en-US"),
    onInput: (v) => {
      state.tokens = v;
      show(false);
    },
  });
  const show = (animate = true) => {
    const last = out.querySelector<HTMLElement>(".lab-kv-sharing-cap i")?.style.transform;
    out.innerHTML = diagram(state);
    if (animate) refresh();
    if (env.calm || document.hidden) return;
    const cap = out.querySelector<HTMLElement>(".lab-kv-sharing-cap i");
    if (cap && last && cap.style.transform !== last)
      cap.animate([{ transform: last }, { transform: cap.style.transform }], {
        duration: 180,
        easing: "ease-out",
      });
    if (animate && last)
      for (const wire of out.querySelectorAll("path"))
        wire.animate([{ strokeDasharray: "0 220" }, { strokeDasharray: "220 0" }], {
          duration: 230,
          easing: "ease-out",
        });
  };
  stage.append(
    h(
      "div",
      { class: "lab-kv-sharing-scene" },
      out,
      h("div", { "data-diagram-dials": "" }, options.element, group.element),
      h("small", {}, note),
    ),
  );
  const refresh = curve(
    stage,
    length,
    (v) => cache(state.mode, v, state.group).bytes / 2 ** 30,
    (v) => `${v.toFixed(2)} GiB`,
  );
  show();
  return () => stage.replaceChildren();
};
