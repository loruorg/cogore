import { outcome, part } from "../kit/plot";
import { between, bind, challenge, checked, type Field, fields, list } from "../kit/state";
import type { LabMount } from "../lab";
import { bytes, merge, pairs, sample } from "./model";
import { picture, still } from "./still";

const text: Field<string> = {
  example: sample,
  valid: (v): v is string => typeof v === "string" && v.length <= 64 && !/[\r\n]/.test(v),
};
function replay(source: string, choices: number[], history: string[][]) {
  let tokens = bytes(source);
  for (const key of choices) {
    const rows = pairs(tokens);
    const choice = rows[key];
    if (!choice || choice.count < 2 || choice.count !== rows[0]?.count) return;
    history.push(tokens);
    tokens = merge(tokens, choice);
  }
  return tokens;
}
export const settings = challenge(
  checked(
    fields(text, list(between(0, 2), 0, 192)),
    ([source, choices]) => !!replay(source, choices, []),
  ),
  ([source, choices]) => {
    const size = bytes(source).length;
    return size >= 16 && (replay(source, choices, [])?.length ?? Infinity) * 4 <= size;
  },
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const field = part<HTMLInputElement>(stage, "input");
  const panel = part(stage, "[data-picture]");
  const undo = part<HTMLButtonElement>(stage, ".lab-bpe-merges-actions button");
  const reset = part<HTMLButtonElement>(stage, ".lab-bpe-merges-actions button:last-child");
  let tokens = bytes(sample);
  const history: string[][] = [];
  let choices: number[] = [];
  bind(
    stage,
    settings,
    () => [field.value, choices],
    ([source, steps]) => {
      field.value = source;
      choices = steps;
      tokens = replay(source, steps, history) ?? bytes(source);
    },
    () =>
      `${bytes(field.value).length} bytes become ${tokens.length} tokens in ${history.length} merges.`,
  );
  field.readOnly = false;
  reset.disabled = false;
  function draw(note = "") {
    panel.innerHTML = picture(tokens, bytes(field.value).length, history.length, note, true);
    undo.disabled = !history.length;
  }
  field.oninput = () => {
    tokens = bytes(field.value);
    history.length = 0;
    choices = [];
    draw();
  };
  reset.onclick = () => {
    field.value = sample;
    tokens = bytes(sample);
    history.length = 0;
    choices = [];
    draw();
  };
  undo.onclick = () => {
    choices.pop();
    tokens = history.pop() ?? tokens;
    draw();
  };
  panel.onclick = (event) => {
    if (!(event.target instanceof Element)) return;
    const key = event.target.closest("button")?.dataset.pair;
    if (!key) return;
    const rows = pairs(tokens);
    const choice = rows[Number(key)];
    if (!choice) return;
    if (choice.count !== rows[0]?.count) {
      part(panel, "[data-note]").outerHTML = outcome(
        false,
        "A pair occurs more often. Compare the counts.",
      );
      return;
    }
    choices.push(Number(key));
    history.push(tokens);
    tokens = merge(tokens, choice);
    const removed = (history.at(-1)?.length ?? 0) - tokens.length;
    draw(
      removed < choice.count
        ? `${choice.count} matches overlap. Only ${removed} can merge.${tokens.length <= bytes(field.value).length / 2 ? " Goal met." : ""}`
        : "",
    );
    if (event.detail === 0) (panel.querySelector("button") ?? undo).focus();
    if (!env.calm)
      for (const item of panel.querySelectorAll(".lab-bpe-merges-strip span")) {
        item.animate([{ transform: "translateX(8px)" }, { transform: "none" }], {
          duration: 200,
          easing: "ease-out",
        });
      }
  };
  draw();
  return () => stage.replaceChildren();
};
