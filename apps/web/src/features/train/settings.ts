import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n-core";
import { type Config, fields, knobs, plan, presets, stepShare } from "./game";
import { element } from "./session";

export function settings(root: HTMLElement, config: Config, t: Translate, change: () => void) {
  const setup = element<HTMLFieldSetElement>(root, "[data-config]");
  const presetsUI = [...setup.querySelectorAll<HTMLButtonElement>("[data-preset]")];
  const seed = element<HTMLInputElement>(setup, "[name=seed]");
  const rate = element<HTMLInputElement>(setup, "[name=rate]");
  const split = element(setup, ".train-split span");
  const more = element<HTMLDetailsElement>(setup, "[data-more]");
  function refresh() {
    const estimate = plan(config);
    for (const [i, button] of presetsUI.entries()) {
      const preset = presets[i];
      button.setAttribute(
        "aria-pressed",
        String(!!preset && fields.every((k) => preset[k] === config[k])),
      );
    }
    for (const name of ["parameters", "steps"] as const) {
      element(setup, `[data-stat=${name}]`).textContent = estimate[name].toLocaleString("en");
    }
    element(setup, "[data-stat=tokens]").textContent = t("train.tokenTotal", {
      tokens: estimate.tokens.toLocaleString("en"),
    });
    split.style.width = `${100 * stepShare(estimate.cost)}%`;
    element(setup, "[data-stat=rate]").textContent = String(config.rate);
    rate.setAttribute("aria-valuetext", String(config.rate));
    change();
  }
  function use(c: Config) {
    Object.assign(config, c);
    for (const key of fields) {
      if (key === "rate") rate.value = String(knobs.rate.indexOf(c.rate));
      else
        element<HTMLInputElement>(setup, `input[name="${key}"][value="${c[key]}"]`).checked = true;
    }
    seed.value = String(c.seed);
    refresh();
  }
  for (const [i, button] of presetsUI.entries()) {
    button.onclick = () => {
      const preset = presets[i];
      if (preset) {
        feedback("pick");
        use({ ...preset, seed: config.seed });
      }
    };
  }
  for (const key of fields) {
    if (key === "rate") continue;
    for (const radio of setup.querySelectorAll<HTMLInputElement>(`input[name="${key}"]`)) {
      radio.onchange = () => {
        feedback("pick");
        config[key] = Number(radio.value);
        refresh();
      };
    }
  }
  rate.oninput = () => {
    const value = knobs.rate[rate.valueAsNumber];
    if (value === undefined) return;
    config.rate = value;
    refresh();
  };
  rate.onchange = () => feedback("pick");
  seed.oninput = () => {
    if (seed.validity.valid) {
      config.seed = seed.valueAsNumber;
      refresh();
    }
  };
  return {
    use,
    lock(value: boolean) {
      setup.disabled = value;
    },
    read() {
      if (seed.validity.valid) return config;
      more.open = true;
      seed.reportValidity();
      return null;
    },
  };
}
