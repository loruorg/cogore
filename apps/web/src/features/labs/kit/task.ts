import { dayOf } from "@cogore/study/game";
import { feedback } from "../../../lib/feedback";
import type { LabEnv } from "../lab";
import { finishLab } from "./daily";
import { readings } from "./redraw";
import { snapshots } from "./state";

/** A drawing states the result from its model. A still or an initial render earns nothing. */
export function task(stage: HTMLElement, env: LabEnv, id: string) {
  const lab = stage.closest(".lab");
  const status = lab?.querySelector<HTMLElement>("[data-lab-status]");
  const goals = status?.closest<HTMLElement>(".lab-goals");
  const check = goals?.querySelector<HTMLButtonElement>("[data-check-next]");
  const retry = lab?.querySelector<HTMLElement>(".lab-resave");
  const state = snapshots.get(stage);
  if (!status || !goals || !check || !state || !retry) return;
  const options = { signal: env.signal };
  const solved = () => !!stage.querySelector('[data-lab-solved="true"]');
  const update = readings(stage, env);
  let passed = solved();
  let pressed: HTMLButtonElement | null = null;
  let repeat = false;
  let first: string | undefined;
  let moved = false;
  let complete = false;
  const next = goals.querySelector<HTMLElement>("[data-second]");
  const tip = next?.dataset.tip;
  // The second target can reverse the first limit. Retire advice for the old limit.
  const explain = () => {
    if (!tip || first === undefined) return;
    const note = stage.querySelector<HTMLElement>(
      "[data-note], [data-gauge] p, [data-diagram] figcaption, [data-experiment] > p",
    );
    if (note && note.textContent !== tip) note.textContent = tip;
  };
  if (tip) stage.addEventListener("input", explain, options);
  const save = () => {
    retry.hidden = true;
    status.dataset.day = dayOf(Date.now());
    void finishLab(id).catch(() => {
      delete status.dataset.day;
      retry.hidden = false;
    });
  };
  retry.querySelector("button")?.addEventListener("click", save, options);
  const result = () => {
    if (!repeat) update();
    const before = passed;
    passed = solved();
    const earned = passed && !before;
    if (earned && status.dataset.day !== dayOf(Date.now())) save();
    if (first === undefined) {
      if (!earned) return false;
      first = state.code();
      goals.dataset.next = "";
      goals.querySelector("[data-first]")?.setAttribute("aria-hidden", "true");
      next?.removeAttribute("aria-hidden");
      explain();
      status.textContent = "✓ 1/2";
      status.setAttribute("aria-label", status.dataset.one ?? "");
      // A first solution can meet both limits. Let the learner confirm it deliberately.
      check.hidden = !state.second(passed);
      feedback("finish");
      return true;
    }
    explain();
    if (complete) return false;
    moved ||= first !== state.code();
    if (moved) check.hidden = true;
    if (!moved || !state.second(passed)) return false;
    return finish();
  };
  const finish = () => {
    complete = true;
    check.hidden = true;
    status.textContent = "✓ 2/2";
    status.setAttribute("aria-label", status.dataset.both ?? "");
    goals.dataset.complete = "";
    feedback("perfect");
    return true;
  };
  check.addEventListener(
    "click",
    () => {
      if (!complete && state.second(solved())) finish();
    },
    options,
  );
  // The last frame of a run can arrive after the initiating click.
  stage.addEventListener("lab:result", result, options);
  stage.addEventListener(
    "change",
    (event) => {
      const target = event.target;
      if (
        result() ||
        repeat ||
        !(target instanceof HTMLInputElement || target instanceof HTMLSelectElement)
      )
        return;
      if (target.type === "range") {
        feedback("tap");
      } else if (target.type === "checkbox") feedback(target.checked ? "connect" : "cut");
      else if (target.type !== "text") feedback("pick");
    },
    options,
  );
  stage.addEventListener(
    "click",
    (event) => {
      if (!(event.target instanceof Element) || event.target.closest("input,label,select")) return;
      const button = event.target.closest("button");
      if (result() || repeat || !button) return;
      const sound = button.dataset.sound;
      feedback(sound === "connect" || sound === "cut" || sound === "land" ? sound : "pick");
    },
    options,
  );
  stage.addEventListener(
    "keydown",
    (event) => {
      repeat = event.repeat;
      if (event.key.startsWith("Arrow") && !(event.target instanceof HTMLInputElement)) result();
    },
    options,
  );
  stage.addEventListener(
    "keyup",
    () => {
      repeat = false;
    },
    options,
  );
  stage.addEventListener(
    "pointerdown",
    (event) => {
      repeat = false;
      delete stage.dataset.moved;
      pressed =
        event.isPrimary && event.target instanceof Element ? event.target.closest("button") : null;
    },
    { ...options, capture: true },
  );
  stage.addEventListener(
    "pointercancel",
    () => {
      pressed = null;
      delete stage.dataset.moved;
    },
    options,
  );
  stage.addEventListener(
    "pointerup",
    (event) => {
      if (
        event.target instanceof Element &&
        !event.target.closest("button,input,label,select") &&
        (pressed || stage.hasAttribute("data-moved")) &&
        !result()
      ) {
        const sound = pressed?.dataset.sound;
        feedback(sound === "cut" || sound === "connect" ? sound : "land");
      }
      pressed = null;
      delete stage.dataset.moved;
    },
    options,
  );
}
