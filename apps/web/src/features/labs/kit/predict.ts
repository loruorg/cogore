import { h } from "./dom";
import { snapshots } from "./state";

/** Use the same input as a hand or key press. Read the answer from the model after the change. */
export function predict(
  stage: HTMLElement,
  control: HTMLElement,
  value: number,
  question: string,
  choices: readonly [string, string, string],
  result: () => string,
) {
  const box = stage.closest(".lab")?.querySelector<HTMLElement>("[data-predict]");
  const range =
    control instanceof HTMLInputElement
      ? control
      : control.querySelector<HTMLInputElement>('input[type="range"]');
  if (!box || !range || snapshots.get(stage)?.restored) return;
  stage.after(box);
  const initial = snapshots.get(stage)?.code();
  const controller = new AbortController();
  const skip = () => {
    controller.abort();
    box.hidden = true;
  };
  const dismiss = () => {
    if (initial !== snapshots.get(stage)?.code()) skip();
  };
  for (const event of ["change", "click", "keyup", "pointerup", "lab:result"])
    stage.addEventListener(event, dismiss, { signal: controller.signal });
  const choose = (answer: string) => {
    controller.abort();
    range.valueAsNumber = value;
    range.dispatchEvent(new Event("input", { bubbles: true }));
    range.dispatchEvent(new Event("change", { bubbles: true }));
    const readout = h(
      "div",
      { role: "status", tabindex: -1 },
      h("span", {}, box.dataset.guess, h("strong", {}, answer)),
      h("span", {}, box.dataset.actual, h("strong", {}, result())),
    );
    box.lastElementChild?.replaceWith(readout);
    readout.focus({ preventScroll: true });
  };
  box.append(
    h("p", {}, question),
    h(
      "div",
      {},
      ...choices.map((answer) =>
        h("button", { type: "button", onclick: () => choose(answer) }, answer),
      ),
      h("button", { type: "button", onclick: skip }, box.dataset.skip),
    ),
  );
  box.hidden = false;
}
