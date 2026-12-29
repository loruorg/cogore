import { bind, challenge, checked, fields, list, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { agent, done, observe, reset, step, type Tool, tools } from "./model";
import { picture } from "./still";
import { actions, button, exhibit } from "./view";
export const settings = challenge(
  checked(
    fields(oneOf("A", "B"), list(oneOf(...tools), 0, 3)),
    ([, calls]) => !calls.slice(0, -1).includes("Close"),
  ),
  ([duplicate, calls], met) =>
    met && duplicate === "A" && calls[0] === "Inspect" && calls.length === 3,
);

export const mount: LabMount = (stage, env) => {
  let world = reset();
  bind(
    stage,
    settings,
    () => [world.duplicate, world.calls],
    (v) => {
      world = v[1].reduce(step, reset(v[0]));
    },
  );
  const act = (tool: Tool) => {
    world = step(world, tool);
    advance.textContent = done(world) ? "Try another" : "Step agent";
    ui.paint();
    if (!env.calm) {
      const mark = stage.querySelector("[data-recent] svg");
      mark?.animate([{ transform: "translateX(-22px) scale(0.8)" }, { transform: "none" }], {
        duration: 240,
        easing: "ease-out",
      });
    }
    if (done(world)) advance.focus({ preventScroll: true });
  };
  const ui = exhibit(stage, env, () => picture(world, true), {
    press: (key) => {
      const tool = tools[Number(key)];
      if (tool) act(tool);
    },
  });
  function clear(swap = false) {
    world = reset(swap ? (world.duplicate === "A" ? "B" : "A") : world.duplicate);
    advance.textContent = "Step agent";
    ui.paint();
  }
  const advance = button(
    done(world) ? "Try another" : "Step agent",
    () => (done(world) ? clear(true) : act(agent(observe(world)))),
    true,
  );
  stage.append(
    actions(
      advance,
      button("Swap charges", () => clear(true)),
      button("Reset", () => clear()),
    ),
  );
  return ui.close;
};
