import { between, bind, challenge, fields, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { plan, start } from "./model";
import { calendar, terms } from "./still";
export const settings = challenge(
  fields(between(1, 8), oneOf(1, 2, 4, 6, 8), between(30, 60, 5), oneOf(0.7, 1, 1.4, 2, 2.8)),
  ([racks, years, util, trillion]) => {
    const p = plan({ racks, years, util, trillion });
    return trillion === 2 && p.days < 12 && p.cost < 850000;
  },
);

export const mount: LabMount = (stage, env) => {
  const input = { ...start };
  bind(
    stage,
    settings,
    () => [input.racks, input.years, input.util, input.trillion],
    (v) => {
      [input.racks, input.years, input.util, input.trillion] = v;
    },
  );
  const view = h("div", { class: "lab-run-planner-output", role: "status" });
  const racks = h("div", {
    class: "lab-run-planner-pool",
    role: "group",
    "aria-label": "Reserve groups of 256 GPUs",
  });
  const show = () => {
    const previous = [...view.querySelectorAll("i")].map((bar) => bar.style.transform);
    const active = document.activeElement;
    const day =
      active instanceof HTMLElement && view.contains(active) ? active.dataset.dayEnd : undefined;
    view.innerHTML = calendar(input, true);
    if (day)
      view
        .querySelector<HTMLButtonElement>(`[data-day-end="${day}"]`)
        ?.focus({ preventScroll: true });
    Array.from(racks.children).forEach((node, i) => {
      node.setAttribute("aria-pressed", String(i < input.racks));
    });
    if (!env.calm && previous.length) {
      view.querySelectorAll("i").forEach((bar, i) => {
        if (previous[i] !== bar.style.transform)
          bar.animate([{ transform: previous[i] ?? "none" }, { transform: bar.style.transform }], {
            duration: 160,
            easing: "ease-out",
          });
      });
    }
  };
  // Pick the smallest pool that finishes by the selected day.
  view.addEventListener("click", (event) => {
    const day = event.target instanceof Element ? event.target.closest("[data-day-end]") : null;
    if (!day) return;
    const end = Number(day.getAttribute("data-day-end"));
    let n = 1;
    while (n < 8 && plan({ ...input, racks: n }).days > end) n++;
    input.racks = n;
    show();
  });
  for (let n = 1; n <= 8; n++) {
    const select = () => {
      input.racks = n;
      show();
    };
    const rack = h(
      "button",
      { type: "button", "aria-label": `Reserve ${256 * n} GPUs`, onclick: select },
      String(n),
    );
    rack.addEventListener(
      "pointerenter",
      (e) => {
        if (e.buttons === 1) select();
      },
      { signal: env.signal },
    );
    racks.append(rack);
  }
  const field = (name: "util" | "years" | "trillion", label: string, values: number[]) => {
    return segments({
      label,
      value: String(input[name]),
      choices: values.map((n) => ({ value: String(n), label: String(n) })),
      onInput(value) {
        input[name] = Number(value);
        show();
      },
    }).element;
  };
  stage.append(
    h(
      "div",
      { class: "lab-run-planner-scene" },
      view,
      h("div", {}, h("small", {}, "Reserve groups of 256 GPUs"), racks),
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-run-planner-fields" },
        field("util", "FLOP use (%)", [30, 35, 40, 45, 50, 55, 60]),
        field("years", "GPU MTBF (years)", [1, 2, 4, 6, 8]),
        field("trillion", "Tokens (trillions)", [0.7, 1, 1.4, 2, 2.8]),
      ),
      h("small", {}, terms),
    ),
  );
  show();
  return () => stage.replaceChildren();
};
