import { actions, button, check, exhibit } from "../environment-loop/view";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { train, weak } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(flag, flag, between(0, 1000), between(0, 3)),
  ([once, verify, round, selected]) => {
    const q = train({ once, verify }, round);
    return (
      q.fixed > 0.99 && q.options[selected]?.reward === Math.max(...q.options.map((v) => v.reward))
    );
  },
);

export const mount: LabMount = (stage, env) => {
  const rules = { ...weak };
  let round = 0,
    selected = 0;
  bind(
    stage,
    settings,
    () => [rules.once, rules.verify, round, selected],
    (v) => {
      [rules.once, rules.verify, round, selected] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(rules, round, selected, true), {
    press: (key) => {
      selected = Number(key);
      ui.paint();
    },
  });
  function step() {
    round++;
    const { share } = train(rules, round);
    selected = share.indexOf(Math.max(...share));
  }
  function reset() {
    ui.stop();
    round = 0;
    ui.paint();
  }
  const controls = actions(
    check("Pay once", rules.once, (v) => {
      rules.once = v;
      reset();
    }),
    check("Verify refund", rules.verify, (v) => {
      rules.verify = v;
      reset();
    }),
  );
  stage.append(
    controls,
    actions(
      button("Train 12 rounds", () => ui.play(12, 0.16, step), true),
      button("One round", () => {
        ui.stop();
        step();
        ui.paint();
      }),
      button("Reset", reset),
    ),
  );
  return ui.close;
};
