import { between, bind, challenge, checked, fields, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { type Format, formats, layout } from "./model";
import { bits, initial, result } from "./still";
export const settings = challenge(
  checked(
    fields(oneOf("FP8 E4M3", "FP16", "BF16", "FP32"), between(0, 4294967295)),
    ([format, bits]) => bits < 2 * layout(format).sign,
  ),
  ([format], met) => met && format === "FP16",
);

export const mount: LabMount = (stage, env) => {
  let name: Format = initial;
  let word = layout(name).one;
  const field = h("div", { class: "lab-float-bits-bits" });
  const out = h("div", { class: "lab-float-bits-result", role: "status" });
  bind(
    stage,
    settings,
    () => [name, word],
    (v) => {
      [name, word] = v;
    },
  );
  const show = () => {
    field.innerHTML = bits(name, word, true);
    out.innerHTML = result(name, word);
    if (!env.calm)
      out
        .querySelector("dd")
        ?.animate([{ transform: "translateY(5px)" }, { transform: "none" }], { duration: 160 });
  };
  const format = segments<Format>({
    label: "Format",
    value: name,
    choices: (Object.keys(formats) as Format[]).map((value) => ({ value, label: value })),
    onInput(value) {
      name = value;
      word = layout(name).one;
      show();
    },
  });
  field.addEventListener(
    "click",
    (event) => {
      if (!(event.target instanceof HTMLButtonElement)) return;
      const bit = Number(event.target.dataset.bit);
      const step = 2 ** bit;
      word += Math.floor(word / step) % 2 ? -step : step;
      show();
      field.querySelector<HTMLButtonElement>(`[data-bit="${bit}"]`)?.focus({ preventScroll: true });
    },
    { signal: env.signal },
  );
  const set = (key: "one" | "max") => () => {
    word = layout(name)[key];
    show();
  };
  stage.append(
    h(
      "div",
      { class: "lab-float-bits-scene" },
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-float-bits-menu" },
        format.element,
        h(
          "div",
          {},
          h("button", { type: "button", onclick: set("one") }, "One"),
          h("button", { type: "button", onclick: set("max") }, "Max"),
        ),
      ),
      field,
      out,
    ),
  );
  show();
  return () => stage.replaceChildren();
};
