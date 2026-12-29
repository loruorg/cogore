import { outcome } from "../kit/plot";
import { bytes, label, pairs, sample } from "./model";

function safe(token: string) {
  return label(token)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

export function picture(tokens: string[], total: number, steps: number, note = "", live = false) {
  const candidates = pairs(tokens);
  const top = candidates[0];
  const done = !top || top.count < 2;
  const half = total > 0 && tokens.length <= total / 2;
  const strip = tokens
    .map((token, i) => {
      const hit =
        top &&
        top.count >= 2 &&
        ((token === top.left && tokens[i + 1] === top.right) ||
          (token === top.right && tokens[i - 1] === top.left));
      return `<span ${hit ? "data-hit" : ""}>${safe(token)}</span>`;
    })
    .join("");
  const options = done ? [] : candidates.slice(0, 3);
  const buttons = options.map(
    ({ left, right, count }, index) =>
      `<button type="button" data-sound="connect" data-pair="${index}" ${live ? "" : "disabled"} title="${safe(left)} + ${safe(right)}"><b>${safe(left)}<span> + </span>${safe(right)}</b>${count} ${count === 1 ? "pair" : "pairs"}</button>`,
  );
  if (buttons.length > 1) buttons.unshift(...buttons.splice(1, 1));
  const message =
    note ||
    (half
      ? "Goal met. At most half the tokens remain."
      : done
        ? "No pair repeats. Try a longer sample."
        : "Merge a pair. A dot marks a space.");
  return `<div class="lab-bpe-merges-numbers"><strong>${tokens.length}</strong>tokens <span>${total} bytes · ${steps} merges</span></div>
 <div class="lab-bpe-merges-strip" aria-hidden="true">${strip}</div>
 <div class="lab-bpe-merges-pairs">${buttons.join("") || "No repeated pair"}</div>
 ${outcome(half, message)}`;
}
export function still() {
  const tokens = bytes(sample);
  return `<div class="lab-bpe-merges-body">
 <label>Training text<input type="text" name="sample" maxlength="64" value="${sample}" readonly></label>
 <div data-picture role="status" aria-atomic="true">${picture(tokens, tokens.length, 0)}</div>
 <div class="lab-bpe-merges-actions"><button type="button" data-plot-action disabled>Undo</button><button type="button" data-plot-action disabled>Reset</button></div></div>`;
}
