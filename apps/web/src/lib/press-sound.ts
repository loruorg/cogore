/**
 * The small sound of each control. A control needs no code for it: this file listens on the
 * whole page and stays silent when the control already made its own sound in the same event.
 * `data-sound="copy"` on a control picks another sound, `data-sound="none"` picks silence.
 */
import { lastSound, type SoundName, sound, wakeSound } from "./sound";
import { soundNames } from "./sound/score";

const controls =
  "button, summary, a[href], [role=button], [role=tab], [role=menuitem], [role=option], [role=switch], [role=radio]";
const names = new Set<string>(soundNames);

const controlOf = (event: Event) => {
  const control = event.target instanceof Element ? event.target.closest(controls) : null;
  // A link in a sentence is text, not a control.
  return control?.matches("p a, li p a, .prose a:not(.btn)") ? null : control;
};
/** What the press does, from the state before it: afterwards the control can already show the new one. */
function soundOf(control: Element): SoundName {
  const own = control.closest<HTMLElement>("[data-sound]")?.dataset.sound;
  if (own && names.has(own)) return own as SoundName;
  if (control.matches("summary"))
    return control.parentElement?.hasAttribute("open") ? "close" : "open";
  if (control.matches("[data-sheet-close], .sheet-close")) return "close";
  for (const [state, off, on] of [
    ["aria-expanded", "close", "open"],
    ["aria-pressed", "off", "on"],
    ["aria-checked", "off", "on"],
  ] as const) {
    const now = control.getAttribute(state);
    if (now !== null && control.getAttribute("role") !== "radio") return now === "true" ? off : on;
  }
  if (control.matches("[aria-haspopup]")) return "open";
  if (control.matches("[role=tab], [role=option], [role=radio], [aria-current]")) return "pick";
  return control.matches(".btn-primary, [type=submit]") ? "press" : "tap";
}

/** A page inside another site shows no sound switch, so it stays silent. */
if (self === top) listen();

function listen() {
  let next: SoundName | undefined;
  let began = 0;
  let pressed = Number.NEGATIVE_INFINITY;
  /** Silent when a handler of this same event made a sound first. */
  const answer = (name: SoundName, value?: number) => {
    if (lastSound() < began) sound(name, value === undefined ? {} : { value });
  };
  const begin = () => {
    began = performance.now();
  };

  const early = { capture: true, passive: true } as const;
  addEventListener(
    "pointerdown",
    (event) => {
      pressed = performance.now();
      if (
        event.target instanceof Element &&
        event.target.closest(`${controls}, label, input, canvas`)
      )
        wakeSound();
    },
    early,
  );
  addEventListener(
    "keydown",
    () => {
      pressed = performance.now();
    },
    early,
  );
  addEventListener(
    "click",
    (event) => {
      begin();
      const control = controlOf(event);
      next =
        control &&
        control.closest("[data-sound=none]") === null &&
        control.getAttribute("aria-disabled") !== "true"
          ? soundOf(control)
          : undefined;
    },
    early,
  );
  addEventListener("click", () => {
    const name = next;
    next = undefined;
    // A submit follows the click. Its result can have a sound, which then replaces this one.
    if (name) setTimeout(() => answer(name));
  });

  addEventListener("change", begin, early);
  addEventListener("change", (event) => {
    const field = event.target;
    if (!(field instanceof HTMLElement) || field.closest("[data-sound=none]")) return;
    if (field instanceof HTMLSelectElement) answer("pick");
    else if (field instanceof HTMLInputElement) {
      if (field.type === "checkbox") answer(field.checked ? "on" : "off");
      else if (field.type === "radio") answer("pick");
    }
  });

  // A slider clicks through its positions, higher to the right.
  let place = -1;
  addEventListener("input", begin, early);
  addEventListener("input", (event) => {
    const field = event.target;
    if (!(field instanceof HTMLInputElement) || field.type !== "range") return;
    if (field.closest("[data-sound=none]")) return;
    const low = Number(field.min || 0);
    const span = Number(field.max || 100) - low;
    const value = span > 0 ? (Number(field.value) - low) / span : 0;
    const at = Math.round(value * 24);
    if (at !== place) answer("step", value);
    place = at;
  });

  addEventListener("invalid", begin, early);
  addEventListener("invalid", () => answer("deny"), true);
  // Esc, the backdrop and a drag close a sheet with no click on a control.
  addEventListener(
    "close",
    (event) => {
      if (!(event.target instanceof HTMLDialogElement)) return;
      const now = performance.now();
      if (now - pressed < 600 && now - lastSound() > 250) sound("close");
    },
    true,
  );
}
