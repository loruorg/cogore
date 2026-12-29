import { between, bind, challenge, fields, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { nearest, rotation, start } from "./model";
import { caption, dial, point, report } from "./still";
export const settings = challenge(
  fields(between(0, 256), between(0, 256), oneOf(1, 4)),
  ([q, k, stretch]) => stretch === 4 && q > k && rotation({ q, k, stretch }).score < -0.999,
);

export const mount: LabMount = (stage, env) => {
  const state = { ...start };
  bind(
    stage,
    settings,
    () => [state.q, state.k, state.stretch],
    (v) => {
      [state.q, state.k, state.stretch] = v;
    },
  );
  const image = h("div");
  const info = h("div", { class: "lab-rotary-dial-info", role: "status" });
  const face = h("div", { class: "lab-rotary-dial-dial" }, image);
  const handle = (key: "q" | "k") => {
    let dragged = false;
    const input = h("input", {
      type: "range",
      min: 0,
      max: 256,
      "aria-label": key === "q" ? "Query position" : "Key position",
    });
    input.oninput = () => {
      state[key] = input.valueAsNumber;
      show();
    };
    input.onpointerdown = (e) => {
      if (!e.isPrimary || e.button !== 0) return;
      dragged = false;
      e.preventDefault();
      input.setPointerCapture(e.pointerId);
      input.focus({ preventScroll: true });
    };
    input.onpointerup = (e) => {
      if (!input.hasPointerCapture(e.pointerId)) return;
      if (!dragged) {
        state[key] += state[key] < 256 ? 1 : -1;
        show();
      }
      input.dispatchEvent(new Event("change", { bubbles: true }));
    };
    input.onpointermove = (e) => {
      if (!input.hasPointerCapture(e.pointerId)) return;
      const r = face.getBoundingClientRect();
      const angle = Math.atan2(r.top + r.height / 2 - e.clientY, e.clientX - r.left - r.width / 2);
      const next = nearest(angle, state[key], state.stretch);
      if (next === state[key]) return;
      dragged = true;
      state[key] = next;
      show();
    };
    face.append(input);
    return input;
  };
  face.addEventListener("click", (event) => {
    if (event.target instanceof HTMLInputElement) return;
    const r = face.getBoundingClientRect();
    const dx = event.clientX - r.left - r.width / 2;
    const dy = r.top + r.height / 2 - event.clientY;
    const key = (Math.hypot(dx, dy) * 280) / r.width > 93 ? "q" : "k";
    state[key] = nearest(Math.atan2(dy, dx), state[key], state.stretch);
    show();
    (key === "q" ? q : k).dispatchEvent(new Event("change", { bubbles: true }));
  });
  const q = handle("q"),
    k = handle("k");
  const stretch = segments({
    label: "Stretch",
    value: String(state.stretch),
    choices: ["1", "4"].map((value) => ({ label: `${value}×`, value })),
    onInput(value) {
      state.stretch = Number(value);
      show();
    },
  });
  const show = () => {
    const { a, b } = rotation(state);
    image.innerHTML = dial(state);
    move.disabled = Math.abs(state.q - state.k) === 256;
    info.innerHTML = report(state);
    stretch.set(String(state.stretch));
    for (const [input, v, r, pos] of [
      [q, a, 116, state.q],
      [k, b, 70, state.k],
    ] as const) {
      const p = point(v, r);
      input.value = String(pos);
      input.style.left = `${p.x / 2.8}%`;
      input.style.top = `${p.y / 2.8}%`;
    }
  };
  const move = h(
    "button",
    {
      type: "button",
      onclick: () => {
        const room = 256 - Math.max(state.q, state.k);
        const shift = room > 0 ? Math.min(10, room) : -Math.min(10, state.q, state.k);
        state.q += shift;
        state.k += shift;
        show();
        if (!env.calm)
          image.animate(
            [
              { transform: `rotate(${(shift * 0.1) / state.stretch}rad)` },
              { transform: "rotate(0rad)" },
            ],
            { duration: 230 },
          );
      },
    },
    "Shift both",
  );
  const reset = h(
    "button",
    {
      type: "button",
      onclick: () => {
        Object.assign(state, start);
        show();
      },
    },
    "Reset",
  );
  stage.append(
    h(
      "div",
      { class: "lab-rotary-dial-scene" },
      h("div", { class: "lab-rotary-dial-face" }, face, info),
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-rotary-dial-tools" },
        stretch.element,
        h("div", {}, move, reset),
      ),
      h("small", {}, caption),
    ),
  );
  show();
  return () => stage.replaceChildren();
};
