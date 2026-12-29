import { toggle } from "../kit/controls";
import { part } from "../kit/plot";
import { between, bind, challenge, checked, fields, flag, list } from "../kit/state";
import type { LabMount } from "../lab";
import { documents, pack } from "./model";
import { picture, still } from "./still";
export const settings = challenge(
  checked(
    fields(list(between(0, 3), 4), between(-1, 3), flag),
    ([ids]) => new Set(ids).size === 4,
    [[0, 1, 2, 3], -1, false],
  ),
  ([order], met) => met && (order[0] ?? 0) > 1 && (order[2] ?? 0) > 1,
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const deck = part(stage, ".lab-packing-rows-deck");
  const buttons = [...deck.querySelectorAll("button")];
  const mask = toggle({ label: "Isolate documents", value: false, onInput: () => draw() });
  part(stage, ".lab-toggle").replaceWith(mask.element);
  const panel = part(stage, "[data-picture]");
  const reset = part<HTMLButtonElement>(stage, ".lab-packing-rows-actions button");
  let order = [0, 1, 2, 3];
  let first = -1;
  bind(
    stage,
    settings,
    () => [order, first, mask.value()],
    (v) => {
      [order, first] = v;
      mask.set(v[2]);
      draw();
    },
    () => {
      const { padding, leaks } = pack(order, mask.value());
      return `${padding} pad tokens · ${leaks} links between documents`;
    },
  );
  function draw() {
    buttons.forEach((button, i) => {
      const id = order[i] ?? 0;
      button.innerHTML = `<b>${"ABCD"[id]}</b> ${documents[id]}`;
      button.setAttribute("aria-pressed", String(first === i));
      button.setAttribute(
        "aria-label",
        `Document ${"ABCD"[id]}, ${documents[id]} tokens, slot ${i + 1}`,
      );
    });
    panel.innerHTML = picture(order, mask.value(), first);
  }
  function swap(a: number, b: number) {
    const x = order[a],
      y = order[b];
    if (x === undefined || y === undefined) return;
    order[a] = y;
    order[b] = x;
    first = -1;
    draw();
    if (!env.calm)
      for (const i of [a, b])
        buttons[i]?.animate(
          [{ transform: `translateX(${i === a ? b - a : a - b}00%)` }, { transform: "none" }],
          { duration: 200, easing: "ease-out" },
        );
  }
  buttons.forEach((button, i) => {
    button.disabled = false;
    let dropped = false;
    button.onclick = (e) => {
      if (dropped && e.detail) return;
      if (first >= 0) swap(first, i);
      else {
        first = i;
        draw();
      }
    };
    button.onpointerdown = (e) => {
      if (!e.isPrimary || e.button !== 0) return;
      dropped = false;
      button.setPointerCapture(e.pointerId);
    };
    button.onpointermove = (e) => {
      if (button.hasPointerCapture(e.pointerId)) {
        const box = deck.getBoundingClientRect();
        button.style.translate = `${e.clientX - box.left - (box.width * (i + 0.5)) / 4}px 0`;
      }
    };
    button.onlostpointercapture = () => {
      button.style.translate = "";
    };
    button.onpointerup = (e) => {
      if (!button.hasPointerCapture(e.pointerId)) return;
      const box = deck.getBoundingClientRect();
      const to = Math.floor((4 * (e.clientX - box.left)) / box.width);
      if (to >= 0 && to < 4 && to !== i) {
        swap(i, to);
        dropped = true;
      }
    };
  });

  reset.disabled = false;

  reset.onclick = () => {
    order = [0, 1, 2, 3];
    first = -1;
    mask.set(false);
    draw();
  };
  draw();
  return () => stage.replaceChildren();
};
