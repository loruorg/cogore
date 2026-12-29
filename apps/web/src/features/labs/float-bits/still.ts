import { decode, type Format, formats, layout, probe, spacing } from "./model";
export const initial = "FP8 E4M3";
const exponent = (n: number) => `<sup>${String(n).replace("-", "−")}</sup>`;
export const fmt = (v: number) => {
  if (Object.is(v, -0)) return "−0";
  const [base, power] = String(Number(v.toPrecision(9))).split("e");
  return power ? `${base} × 10${exponent(Number(power))}` : base;
};
export function bits(name: Format, word: number, live: boolean) {
  const { exp, fraction } = layout(name);
  return [
    [1, "Sign"],
    [exp, "Exponent"],
    [fraction, "Fraction"],
  ]
    .map(([len, label], row) => {
      const n = Number(len);
      const offset = [exp + fraction, fraction, 0][row] ?? 0;
      const cells = Array.from({ length: n }, (_, i) => {
        const bit = offset + n - 1 - i;
        const flag = Math.floor(word / 2 ** bit) % 2;
        return live
          ? `<button type="button" data-bit="${bit}" aria-label="${label} bit ${n - i - 1}" aria-pressed="${!!flag}">${flag}</button>`
          : `<span aria-hidden="true" data-set="${flag}">${flag}</span>`;
      }).join("");
      return `<div><small>${label}</small><div class="lab-float-bits-row">${cells}</div></div>`;
    })
    .join("");
}
function compare(value: number, compact: boolean) {
  const power = Number.isFinite(value) && value !== 0 ? Math.floor(Math.log2(Math.abs(value))) : 0;
  const rows = (Object.keys(formats) as Format[])
    .map((name) => {
      const gap = spacing(name, power);
      const relative = typeof gap === "number" ? Math.min(1, 2 ** (Math.log2(gap) - power + 3)) : 0;
      return `<div><span>${name}</span><i style="transform:scaleX(${relative})"></i><span>${typeof gap === "number" ? `2${exponent(Math.log2(gap))}` : gap}</span></div>`;
    })
    .join("");
  return `<div class="lab-float-bits-compare" data-compact="${compact}"><small>Spacing at 2${exponent(power)}</small>${rows}</div>`;
}
export function result(name: Format, word: number) {
  const { value, gap, stuck, first } = probe(name, word);
  const top = decode(name, layout(name).max);
  const valid = Number.isFinite(value);
  const text = !valid
    ? "Select a finite value."
    : value === first
      ? "✓ First tie that rounds down."
      : stuck
        ? "One disappears. Try a smaller value."
        : "One still changes the value.";
  return `<div class="lab-readouts"><dl><div><dt>Value</dt><dd>${fmt(value)}</dd></div></dl></div><p data-lab-solved="${value === first}" data-state="${value === first ? "good" : valid ? "" : "bad"}">${text}</p>
 <small>Next gap · ${Number.isFinite(gap) ? fmt(gap) : "No finite gap"}</small>
 <small>Maximum · ${fmt(top)}</small>${name === "FP32" ? "" : compare(value, name !== initial)}`;
}
export const still = () =>
  `<div class="lab-float-bits-scene"><p>FP8 E4M3 · Finite range</p><div class="lab-float-bits-bits">${bits(initial, 88, false)}</div><div class="lab-float-bits-result">${result(initial, 88)}</div><p>At a tie, the last bit rounds to even.</p></div>`;
