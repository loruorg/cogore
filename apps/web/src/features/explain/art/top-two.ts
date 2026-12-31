import type { Explainer } from "../explain";

/** The softmax numerators of the scores ln 6, 0, ln 3 and ln 2. */
const masses = [6, 1, 3, 2];
const pitch = 124;
const wide = 108;
const best = [...masses].sort((a, b) => b - a).slice(0, 2);
const total = best.reduce((sum, mass) => sum + mass, 0);
/** The output bar: each expert fills the part that its gate gives it. */
const bar = 270;
const left = (480 - bar) / 2;

let filled = 0;
const experts = masses.map((mass, i) => {
  const center = i * pitch + wide / 2;
  const chosen = best.includes(mass);
  const from = left + (bar * filled) / total;
  const share = (bar * mass) / total;
  if (chosen) filled += mass;
  const start = (480 - wide) / 2 + (wide * (i + 0.5)) / masses.length;
  return { mass, center, chosen, from, share, start, letter: "ABCD"[i] };
});
const stroke = (mass: number) => `style="stroke-width:${mass * 2.5}" pathLength="1"`;

/** The router scores four experts. The two best run, and their gates weight the sum. */
export default {
  id: "top-two",
  lesson: "mixture-of-experts",
  section: "Route one hidden row",
  height: 266,
  seconds: 7,
  art:
    experts
      .map(({ mass, center, chosen, from, share, start, letter }) => {
        const score = `d="M${start} 38C${start} 80 ${center} 60 ${center} 104" ${stroke(mass)}`;
        const box = `x="${center - wide / 2}" y="102" width="${wide}" height="66" rx="12"`;
        const name = (kind: string) =>
          `<text class="big center ${kind}" x="${center}" y="147">${letter}</text>`;
        const middle = from + share / 2;
        return (
          `<path class="line pale" ${score}/>` +
          `<path class="line score ${chosen ? "" : "lost"}" ${score}/>` +
          `<rect class="soft" ${box}/>${name("quiet")}` +
          (chosen
            ? `<path class="line result" d="M${center} 160C${center} 204 ${middle} 184 ${middle} 230" ${stroke(mass)}/>` +
              `<g class="run"><rect class="ink" ${box}/>${name("on-ink")}</g>` +
              `<g class="part"><rect class="ink" x="${from + 2}" y="224" width="${share - 4}" height="42" rx="8"/><text class="num on-ink center" x="${middle}" y="251">${mass}/${total}</text></g>`
            : "")
        );
      })
      .join("") +
    `<rect class="ink" x="${(480 - wide) / 2}" width="${wide}" height="42" rx="10"/><text class="num on-ink center" x="240" y="27">x</text>`,
  css: `
.explain-top-two :is(.pale, .score, .result) { stroke-linecap: butt; }
.explain-top-two .pale { stroke: var(--soft); }
.explain-top-two .lost { opacity: 0; }
.explain-top-two :is(.score, .result) { stroke-dasharray: 1 2; }
.explain-top-two[data-live] {
  .score { animation: top-two-draw var(--loop) var(--ease-in-out) infinite; }
  .lost { animation: top-two-draw var(--loop) var(--ease-in-out) infinite, top-two-lose var(--loop) linear infinite; }
  .run { animation: top-two-run var(--loop) linear infinite; }
  .result { animation: top-two-result var(--loop) var(--ease-in-out) infinite; }
  .part { animation: top-two-part var(--loop) var(--ease-in-out) infinite; }
}
@keyframes top-two-draw {
  0%, 5% { stroke-dashoffset: 1; }
  19%, 100% { stroke-dashoffset: 0; }
}
@keyframes top-two-lose { 0%, 27% { opacity: 1; } 32%, 100% { opacity: 0; } }
@keyframes top-two-run { 0%, 32% { opacity: 0; } 36%, 100% { opacity: 1; } }
@keyframes top-two-result {
  0%, 42% { stroke-dashoffset: 1; }
  54%, 100% { stroke-dashoffset: 0; }
}
@keyframes top-two-part {
  0%, 51.9% { clip-path: inset(0 0 100% 0); opacity: 0; }
  52% { clip-path: inset(0 0 100% 0); opacity: 1; }
  62%, 100% { clip-path: inset(0); opacity: 1; }
}`,
} satisfies Explainer;
