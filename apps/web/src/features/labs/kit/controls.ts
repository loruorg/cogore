import { h } from "./dom";

/**
 * Native inputs with a visible label and a live value. Each control returns its element and
 * a `set` that moves it without a call to `onInput`.
 */
export interface Control<T> {
  element: HTMLElement;
  value(): T;
  set(value: T): void;
}
let serial = 0;
const nextId = () => `lab-control-${++serial}`;

export function slider(options: {
  label: string;
  min: number;
  max: number;
  step: number;
  fine?: boolean;
  value: number;
  /** The value as the learner reads it, with its unit. */
  text(value: number): string;
  onInput(value: number): void;
}): Control<number> {
  const id = nextId();
  const output = h("output", { for: id, class: "lab-value" });
  const input = h("input", {
    id,
    type: "range",
    min: options.min,
    max: options.max,
    step: options.step,
    value: options.value,
  });
  const show = () => {
    const words = options.text(input.valueAsNumber);
    output.textContent = words;
    input.setAttribute("aria-valuetext", words);
    const share = (input.valueAsNumber - options.min) / (options.max - options.min);
    input.style.setProperty("--fill", String(share));
  };
  input.addEventListener("input", () => {
    show();
    options.onInput(input.valueAsNumber);
  });
  const nudge = (up: boolean) =>
    h(
      "button",
      {
        type: "button",
        "data-nudge": true,
        "aria-label": `${options.label} ${up ? "+" : "−"} ${options.text(options.step)}`,
        onclick: () => {
          if (up) input.stepUp();
          else input.stepDown();
          input.dispatchEvent(new Event("input", { bubbles: true }));
        },
      },
      up ? "+" : "−",
    );
  show();
  return {
    element: h(
      "div",
      { class: "lab-slider" },
      h("label", { for: id }, options.label),
      output,
      options.fine && nudge(false),
      input,
      options.fine && nudge(true),
    ),
    value: () => input.valueAsNumber,
    set(value) {
      input.value = String(value);
      show();
    },
  };
}

/** One choice of a few, as a row of radio buttons. */
export function segments<T extends string>(options: {
  label: string;
  choices: readonly { value: T; label: string }[];
  value: T;
  onInput(value: T): void;
}): Control<T> {
  const name = nextId();
  const inputs = options.choices.map((choice) =>
    h("input", {
      type: "radio",
      name,
      value: choice.value,
      checked: choice.value === options.value,
      onchange: () => options.onInput(choice.value),
    }),
  );
  return {
    element: h(
      "fieldset",
      { class: "lab-segments" },
      h("legend", {}, options.label),
      h(
        "div",
        {},
        ...options.choices.map((choice, index) =>
          h("label", {}, inputs[index], h("span", {}, choice.label)),
        ),
      ),
    ),
    value: () => (inputs.find((input) => input.checked)?.value ?? options.value) as T,
    set(value) {
      for (const input of inputs) input.checked = input.value === value;
    },
  };
}

export function toggle(options: {
  label: string;
  value: boolean;
  onInput(value: boolean): void;
}): Control<boolean> {
  const input = h("input", { type: "checkbox", role: "switch", checked: options.value });
  input.addEventListener("change", () => options.onInput(input.checked));
  return {
    element: h("label", { class: "lab-toggle" }, input, h("span", {}, options.label)),
    value: () => input.checked,
    set(value) {
      input.checked = value;
    },
  };
}

/** At most 3 words. `main` marks the one filled button a lab may have. */
export function button(label: string, onPress: () => void, main = false): HTMLButtonElement {
  return h(
    "button",
    { type: "button", class: main ? "btn btn-primary" : "btn btn-secondary", onclick: onPress },
    label,
  );
}

/** The row under the stage. */
export const controls = (...items: HTMLElement[]) => h("div", { class: "lab-controls" }, ...items);

/**
 * Named live values, for example Loss 2.31. Screen readers get the sentence of `say`, at most
 * once per 600 ms, and not each frame.
 */
export function readouts(names: readonly string[]) {
  const values = names.map(() => h("dd", {}));
  const status = h("p", { class: "sr-only", role: "status" });
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    element: h(
      "div",
      { class: "lab-readouts" },
      h("dl", {}, ...names.map((name, index) => h("div", {}, h("dt", {}, name), values[index]))),
      status,
    ),
    show(...next: string[]) {
      next.forEach((value, index) => {
        const cell = values[index];
        if (cell && cell.textContent !== value) cell.textContent = value;
      });
    },
    say(sentence: string) {
      clearTimeout(timer);
      timer = setTimeout(() => {
        status.textContent = sentence;
      }, 600);
    },
  };
}
