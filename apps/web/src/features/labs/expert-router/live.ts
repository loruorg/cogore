import { between, bind, challenge, fields, flag, list, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { balance, experts, start } from "./model";
import { paths, result, stack } from "./still";
export const settings = challenge(
  fields(
    list(between(-1e5, 1e5, 0), 4),
    list(oneOf(null, 0, 1, 2, 3), 12),
    oneOf(1, 1.25, 1.5, 2),
    between(0, 11),
    flag,
  ),
  ([, manual], met) => met && manual.every((v) => v === null),
);

export const mount: LabMount = (stage, env) => {
  let state = start(),
    active = 3;
  let picked = false;
  const plot = h("div");
  const status = h("div", { role: "status" });
  const grid = h("div", { class: "lab-expert-router-grid" });
  bind(
    stage,
    settings,
    () => [state.bias, state.manual, state.factor, active, picked],
    (v) => {
      [state.bias, state.manual, state.factor, active, picked] = v;
    },
  );
  const factor = segments({
    label: "Capacity",
    value: String(state.factor),
    choices: ["1", "1.25", "1.5", "2"].map((value) => ({ value, label: `${value}×` })),
    onInput(value) {
      state.factor = Number(value);
      show();
    },
  });
  const token = h(
    "select",
    {},
    ...state.manual.map((_, i) => h("option", { value: i }, String(i + 1))),
  );
  token.onchange = () => {
    active = Number(token.value);
    picked = true;
    show();
  };
  const show = () => {
    token.value = String(active);
    plot.innerHTML = paths(state, active);
    status.innerHTML = result(state, active);
    Array.from(grid.children).forEach((column, i) => {
      column.innerHTML = stack(state, i, active);
      column.setAttribute(
        "aria-label",
        `Send token ${active + 1} to ${experts[i]}. ${column instanceof HTMLElement ? column.innerText : ""}`,
      );
    });
  };
  const send = (i: number) => {
    state.manual[active] = i;
    picked = false;
    show();
    if (!env.calm)
      grid
        .querySelector("[data-active]")
        ?.animate([{ transform: "translateY(-12px)" }, { transform: "none" }], { duration: 190 });
  };
  for (const [i] of experts.entries())
    grid.append(
      h("button", {
        type: "button",
        "data-index": i,
        onclick: (ev) => {
          if (ev instanceof MouseEvent && ev.detail > 0) return;
          send(i);
        },
      }),
    );
  let from = -1;
  let drag: { x: number; y: number; item: HTMLElement } | undefined;
  const finish = () => {
    if (!drag) return;
    drag.item.style.removeProperty("transform");
    drag.item.removeAttribute("data-drag");
    drag = undefined;
  };
  grid.onpointerdown = (e) => {
    if (!(e.target instanceof HTMLElement) || !e.isPrimary) return;
    from = Number(e.target.closest("button")?.dataset.index);
    if (e.target.dataset.id && !picked) {
      active = Number(e.target.dataset.id);
      show();
      const item = grid.querySelector<HTMLElement>("[data-active]");
      if (item) drag = { x: e.clientX, y: e.clientY, item };
    } else from = -1;
    grid.setPointerCapture(e.pointerId);
  };

  grid.onpointermove = (e) => {
    if (!drag || !grid.hasPointerCapture(e.pointerId)) return;
    drag.item.setAttribute("data-drag", "");
    drag.item.style.transform = `translate(${e.clientX - drag.x}px,${e.clientY - drag.y}px)`;
  };
  grid.onlostpointercapture = finish;
  grid.onpointerup = (e) => {
    if (!e.isPrimary) return;
    finish();
    const column = document.elementFromPoint(e.clientX, e.clientY)?.closest("button");
    if (!column || !grid.contains(column)) return;
    const to = Number(column.dataset.index);
    if (from === to) {
      picked = true;
      return;
    }
    send(to);
  };
  const adjust = h(
    "button",
    {
      type: "button",
      onclick: () => {
        state.bias = balance(state);
        picked = false;
        show();
      },
    },
    "Balance",
  );
  const reset = h(
    "button",
    {
      type: "button",
      onclick: () => {
        state = start();
        active = 3;
        picked = false;
        factor.set("1");
        show();
      },
    },
    "Reset",
  );
  stage.append(
    h(
      "div",
      { class: "lab-expert-router-scene" },
      h("div", {}, plot, grid),
      status,
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-expert-router-fields" },
        factor.element,
        h("div", {}, h("label", {}, "Token ", token), adjust, reset),
      ),
      h("small", {}, "Drag a token. Balance keeps manual routes."),
    ),
  );
  show();
  return () => stage.replaceChildren();
};
