import { between, bind, challenge, checked, fields, list } from "../kit/state";
import type { LabMount } from "../lab";
import { assign, measure, swap } from "./model";
import { screen } from "./screen";
import { panel, picture } from "./still";
export const settings = challenge(
  checked(
    fields(list(between(0, 12), 12), between(-1, 11), between(0, 2)),
    ([order]) => order.slice().sort().join() === assign(false).sort().join(),
    [assign(false), -1, 0],
  ),
  ([slots]) => measure(slots).lanes.every((l) => l.kv === 15 && l.count === 3),
);

export const mount: LabMount = (stage, env) => {
  let slots = assign(false),
    selected = -1;
  let placement = 0;
  function place(mode: number) {
    placement = mode;
    selected = -1;
    if (mode < 2) slots = assign(mode === 1);
  }
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(slots, selected, true),
    (_, mode) => place(mode),
    () => {
      place(0);
      ui.set(0, 0);
    },
  );
  function pick(slot: number) {
    if (slot < 0) return;
    if (selected < 0) selected = slot;
    else {
      swap(slots, selected, slot);
      selected = -1;
      placement = 2;
      ui.set(0, 2);
    }
    ui.paint();
  }
  const at = (node: EventTarget | null) =>
    node instanceof Element
      ? Number(node.closest<HTMLElement>("[data-pick]")?.dataset.pick ?? -1)
      : -1;
  let source = -1;
  const opts = { signal: ui.signal };
  ui.scene.addEventListener(
    "pointerdown",
    (e) => {
      if (!e.isPrimary || e.button !== 0) return;
      source = at(e.target);
      if (source < 0) return;
      ui.scene.setPointerCapture(e.pointerId);
      ui.scene.querySelector(`[data-pick="${source}"]`)?.setAttribute("data-moving", "");
    },
    opts,
  );
  ui.scene.addEventListener(
    "pointermove",
    (e) => {
      if (!ui.scene.hasPointerCapture(e.pointerId)) return;
      const dest = at(document.elementFromPoint(e.clientX, e.clientY));
      for (const b of ui.scene.querySelectorAll<HTMLElement>("[data-pick]"))
        b.toggleAttribute("data-over", Number(b.dataset.pick) === dest);
    },
    opts,
  );
  ui.scene.addEventListener(
    "pointerup",
    (e) => {
      if (!ui.scene.hasPointerCapture(e.pointerId)) return;
      const dest = at(document.elementFromPoint(e.clientX, e.clientY));
      if (dest >= 0 && dest !== source) selected = source;
      pick(dest);
    },
    opts,
  );
  ui.scene.addEventListener(
    "lostpointercapture",
    () => {
      for (const el of ui.scene.querySelectorAll("[data-pick]")) {
        el.removeAttribute("data-moving");
        el.removeAttribute("data-over");
      }
    },
    opts,
  );
  ui.scene.addEventListener(
    "click",
    (e) => {
      if (e.detail === 0) pick(at(e.target));
    },
    opts,
  );
  bind(
    stage,
    settings,
    () => [slots, selected, placement],
    (v) => {
      [slots, selected, placement] = v;
      ui.set(0, placement);
      ui.paint();
    },
  );
  return ui.close;
};
