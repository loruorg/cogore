import { button, toggle } from "../kit/controls";
import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { between, bind, challenge, fields, flag, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, layout, type State } from "./model";
import { draw } from "./still";

export const settings = challenge(
  fields(between(8, 16), oneOf(4, 8), flag, between(0, 8), between(0, 8), oneOf("a", "b")),
  ([prefix, size, shared, a, b, first], met) => {
    const q = layout({ prefix, size, shared, a, b, first });
    return met && size === 4 && q.pages.length === 4 && !q.empty;
  },
);

export const mount: LabMount = (stage, env) => {
  const state: State = { ...initial };
  bind(
    stage,
    settings,
    () => [state.prefix, state.size, state.shared, state.a, state.b, state.first ?? "a"],
    (v) => {
      [state.prefix, state.size, state.shared, state.a, state.b, state.first] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(state));
  function change() {
    ui.update();
    actions.forEach(({ owner, add }) => {
      add.disabled = state[owner] === 8;
    });
  }
  const actions = (["a", "b"] as const).map((owner) => {
    const add = button(`+ Token ${owner.toUpperCase()}`, () => {
      if (state.a + state.b === 0) state.first = owner;
      if (state[owner] < 8) state[owner]++;
      change();
      if (!env.calm && !document.hidden) {
        const branch = ui.picture.querySelectorAll(".lab-kv-pages-branches > div")[
          owner === "a" ? 0 : 1
        ];
        const tokens = branch?.querySelectorAll('[data-slot="new"]');
        tokens?.[tokens.length - 1]?.animate([{ translate: "0 -32px" }, { translate: "0 0" }], {
          duration: 200,
          easing: "ease-out",
        });
      }
    });
    add.className = "lab-kv-pages-add";
    return { owner, add };
  });
  ui.panel.append(h("div", { class: "lab-kv-pages-actions" }, ...actions.map((a) => a.add)));
  const handle = grip("Prefix", 8, 16, 1, state.prefix, (n) => {
    state.prefix = n;
    change();
  });
  handle.className = "lab-kv-pages-grip";
  ui.panel.prepend(handle);
  const sharing = toggle({
    label: "Share prefix",
    value: state.shared,
    onInput(v) {
      state.shared = v;
      change();
    },
  });
  const small = toggle({
    label: "4 slots per page",
    value: state.size === 4,
    onInput(v) {
      state.size = v ? 4 : 8;
      change();
    },
  });
  const reset = button("Clear replies", () => {
    state.a = 0;
    state.b = 0;
    change();
  });
  reset.className = "lab-kv-pages-clear";
  stage.append(h("div", { class: "lab-kv-pages-options" }, sharing.element, small.element, reset));
  change();
  return ui.stop;
};
