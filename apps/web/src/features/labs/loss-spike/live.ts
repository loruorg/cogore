import { redraw } from "../kit/redraw";
import { bind, challenge, fields, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import type { LabMount } from "../lab";
import { type Action, actions, type Cause, causes, hint, trace } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(oneOf(...causes), oneOf(...actions)),
  ([cause, action]) => cause === "Overflow" && (trace(cause, action)[12]?.norm ?? Infinity) < 0.01,
);

export const mount: LabMount = (stage, env) => {
  let cause: Cause = "Bad batch",
    action: Action = "Do nothing";
  bind(
    stage,
    settings,
    () => [cause, action],
    (v) => {
      [cause, action] = v;
    },
  );
  const out = h("div", { class: "lab-loss-spike-output", role: "status" });
  const note = h("p");
  const fault = segments<Cause>({
    label: "Fault",
    value: cause,
    choices: causes.map((value) => ({ value, label: value })),
    onInput(value) {
      cause = value;
      action = "Do nothing";
      remedy.set(action);
      show();
    },
  });
  const remedy = segments<Action>({
    label: "Action",
    value: action,
    choices: actions.map((value) => ({ value, label: value })),
    onInput(value) {
      action = value;
      show();
    },
  });
  const show = () => {
    const focused = out.contains(document.activeElement);
    redraw(out, picture(cause, action, true), env);
    const button = out.querySelector("button");
    if (button) {
      button.onclick = () => {
        action = actions[(actions.indexOf(action) + 1) % actions.length] ?? "Do nothing";
        remedy.set(action);
        show();
      };
      if (focused) button.focus({ preventScroll: true });
    }
    note.textContent =
      action === "Do nothing" ? "Replay from step 4 with one change." : hint[cause];
  };
  stage.append(
    h(
      "div",
      { class: "lab-loss-spike-scene" },
      out,
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-loss-spike-dials" },
        fault.element,
        remedy.element,
      ),
      note,
    ),
  );
  show();
  return () => stage.replaceChildren();
};
