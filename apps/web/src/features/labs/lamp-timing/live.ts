import { nowTranslator } from "../../../lib/i18n-core";
import { sound } from "../../../lib/sound";
import { button, segments, slider } from "../kit/controls";
import { h } from "../kit/dom";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { atTone, change, type Lamp, lampAt } from "./model";
import { picture } from "./still";

export const settings = challenge(
  fields(between(200, 1800, 20), oneOf("A", "B")),
  ([ms, first]) => atTone(ms, first) === "?",
);

export const mount: LabMount = (stage, env) => {
  const t = nowTranslator();
  const panel = h("div", { role: "status", "aria-atomic": "true" });
  let ms = 400;
  let first: Lamp = "A";
  const timers = new Set<number>();
  const clear = () => {
    for (const timer of timers) window.clearTimeout(timer);
    timers.clear();
  };
  const reset = () => {
    clear();
    panel.innerHTML = picture(t, ms, first);
    play.disabled = false;
  };
  const play = button(t("labs.lamp.play"), () => {
    clear();
    play.disabled = true;
    const frame = (time: number) => {
      if (time === ms) sound("count");
      const light = env.calm ? atTone(ms, first) : lampAt(time, first);
      panel.innerHTML = picture(t, ms, first, light, time >= ms && time < ms + 140);
    };
    frame(0);
    for (const time of new Set([change, ms, ms + 140])) {
      timers.add(window.setTimeout(() => frame(time), time));
    }
    timers.add(window.setTimeout(reset, 2000));
  });
  document.addEventListener(
    "visibilitychange",
    () => {
      if (document.hidden) reset();
    },
    { signal: env.signal },
  );
  bind(
    stage,
    settings,
    () => [ms, first],
    ([time, order]) => {
      ms = time;
      first = order;
    },
  );
  const time = slider({
    label: t("labs.lamp.start"),
    min: 200,
    max: 1800,
    step: 20,
    fine: true,
    value: ms,
    text: (value) => `${value} ms`,
    onInput(value) {
      ms = value;
      reset();
    },
  });
  const order = segments<Lamp>({
    label: t("labs.lamp.order"),
    choices: [
      { value: "A", label: "A → B" },
      { value: "B", label: "B → A" },
    ],
    value: first,
    onInput(value) {
      first = value;
      reset();
    },
  });
  stage.append(panel, h("div", { "data-diagram-dials": "" }, time.element, order.element), play);
  reset();
  return () => {
    clear();
    stage.replaceChildren();
  };
};
