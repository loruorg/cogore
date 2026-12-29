import { clamp, loop } from "../kit/motion";
import { drag, part } from "../kit/plot";
import { between, bind, challenge, checked, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { picture, still } from "./still";

export const settings = challenge(
  checked(fields(between(10, 75), between(25, 90)), ([l, r]) => r - l >= 15),
  ([left, right]) => right === 76 && right - left === 15,
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const flow = part(stage, ".lab-data-mixture-flow");
  const panel = part(stage, "[data-picture]");
  const handles = [...flow.querySelectorAll("button")];
  const reset = part<HTMLButtonElement>(stage, ".lab-data-mixture-foot button");
  let left = 45,
    right = 65;
  bind(
    stage,
    settings,
    () => [left, right],
    (v) => {
      [left, right] = v;
    },
    () => `Web ${left}% · Books ${right - left}% · Code ${100 - right}%`,
  );
  let streams = panel.querySelectorAll("[data-flow]");
  function draw() {
    panel.innerHTML = picture(left, right);
    streams = panel.querySelectorAll("[data-flow]");
    handles.forEach((button, i) => {
      button.style.left = `${i ? right : left}%`;
      button.setAttribute(
        "aria-label",
        `${i ? "Books and code" : "Web and books"} split at ${i ? right : left}%. Use left and right arrows.`,
      );
    });
  }
  function set(i: number, x: number) {
    if (i === 0) left = clamp(Math.round(x), 10, right - 15);
    else right = clamp(Math.round(x), left + 15, 90);
    draw();
  }
  const advance = (i: number) => {
    const value = i ? right : left;
    set(i, value >= (i ? 90 : right - 15) ? (i ? left + 15 : 10) : value + 1);
  };
  handles.forEach((button, i) => {
    button.disabled = false;
    button.onkeydown = (e) => {
      if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        set(i, (i ? right : left) + (e.key === "ArrowRight" ? 1 : -1));
      }
    };
    button.onclick = (e) => {
      if (!e.detail) advance(i);
    };
  });
  drag(flow, env, (x, _y, target) => {
    const i =
      target instanceof HTMLButtonElement
        ? handles.indexOf(target)
        : Number(100 * x > (left + right) / 2);
    if (i < 0) return;
    if (target instanceof HTMLButtonElement) advance(i);
    else set(i, x * 100);
    return (x) => set(i, x * 100);
  });
  reset.disabled = false;
  reset.onclick = () => {
    left = 45;
    right = 65;
    draw();
  };
  draw();
  if (!env.calm)
    loop(stage, env, (_, time) => {
      for (const path of streams) path.setAttribute("stroke-dashoffset", String((-time * 26) % 12));
    });
  return () => stage.replaceChildren();
};
