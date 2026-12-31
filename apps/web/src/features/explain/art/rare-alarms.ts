import type { Explainer } from "../explain";

/** One dot is one million of a billion documents. 1 percent of them is contaminated. */
const across = 50;
const down = 20;
const cell = 480 / across;
const bad = 0.01 * across * down;
const found = 0.95 * bad;
const wrong = 0.02 * (across * down - bad);
const all = found + wrong;

const pitch = 480 / all;
const size = 7;
const small = 3.3;
const line = down * cell + 26;
const from = 0.05;
const to = 0.62;
const fall = 0.12;

const part = (value: number) => value - Math.floor(value);
/** A spread without clumps that is the same in each build. */
const scatter = (count: number, seed: number) =>
  Array.from({ length: count }, (_, index) => ({
    x: Math.floor(across * part(seed + index * 0.618034)),
    y: Math.floor(down * part(seed + index * 0.754878)),
  })).sort((a, b) => a.x - b.x);
const center = (index: number) => +((index + 0.5) * cell).toFixed(1);
const when = (x: number) => from + ((to - from) * (x + 0.5)) / across;

const contaminated = scatter(bad, 0.37);
const alarms = [
  { dots: contaminated, count: found, offset: 0, tone: "ink" },
  { dots: scatter(Math.ceil(wrong), 0.11), count: wrong, offset: found, tone: "mid" },
].flatMap(({ dots, count, offset, tone }) =>
  dots.map(({ x, y }, index) => {
    const cx = +((offset + index + 0.5) * pitch).toFixed(1);
    // The last dot of a row stands for less than one million.
    const share = Math.min(1, count - index);
    const cut = share < 1 ? ` clip-path="inset(0 ${Math.round((1 - share) * 100)}% 0 0)"` : "";
    return {
      share,
      art: `<circle class="${tone} fall" style="--x:${(center(x) - cx).toFixed(1)}px;--y:${(center(y) - line).toFixed(1)}px;animation-name:rare-alarms-${x}"${cut} cx="${cx}" cy="${line}" r="${size}"/>`,
      x,
      tone,
    };
  }),
);
const percent = (at: number) => +(at * 100).toFixed(1);
/** The total jumps when the detector passes the column of a document. */
const count = (tone?: string) => {
  let sum = 0;
  return [...new Set(alarms.map(({ x }) => x))]
    .sort((a, b) => a - b)
    .flatMap((column) => {
      const before = sum.toFixed(1);
      for (const { x, share, tone: own } of alarms)
        if (x === column && (!tone || own === tone)) sum += share;
      return [
        `${when(column).toFixed(4)}:${before}`,
        `${(when(column) + 0.0001).toFixed(4)}:${sum.toFixed(1)}`,
      ];
    })
    .join(" ");
};

/** A detector passes the corpus. Its hits are few because there is little to find. */
export default {
  id: "rare-alarms",
  lesson: "bayes-and-likelihood",
  section: "Rare events make weak alarms",
  after: 3,
  height: 278,
  seconds: 8,
  art:
    `<defs><pattern id="rare-alarms-corpus" width="${cell}" height="${cell}" patternUnits="userSpaceOnUse"><circle class="soft" cx="${cell / 2}" cy="${cell / 2}" r="${small}"/></pattern></defs>` +
    `<rect width="480" height="${down * cell}" fill="url(#rare-alarms-corpus)"/>` +
    contaminated
      .map(
        ({ x, y }) =>
          `<circle class="ink" cx="${center(x)}" cy="${center(y)}" r="${small + 0.8}"/>`,
      )
      .join("") +
    `<path class="line scan" d="M0 -4V${down * cell + 4}"/>` +
    alarms.map(({ art }) => art).join("") +
    `<text class="big num ratio" y="272">0.32</text>` +
    `<text class="end" x="480" y="270"><tspan class="num" data-digits="1" data-keys="${count("ink")}">${found.toFixed(1)}</tspan><tspan class="quiet"> of </tspan><tspan class="num" data-digits="1" data-keys="${count()}">${all.toFixed(1)}</tspan><tspan class="quiet"> million</tspan></text>`,
  css: `
.explain-rare-alarms {
  .fall { transform-box: fill-box; transform-origin: center; }
  .scan { opacity: 0; }
}
.explain-rare-alarms[data-live] {
  .fall { animation: rare-alarms-0 var(--loop) var(--ease-in-out) infinite; }
  .scan { animation: rare-alarms-scan var(--loop) linear infinite; }
  .ratio { animation: rare-alarms-ratio var(--loop) linear infinite; }
}
@keyframes rare-alarms-scan {
  0%, ${percent(from)}% { transform: none; opacity: 1; }
  ${percent(to)}% { transform: translateX(480px); opacity: 1; }
  ${percent(to) + 4}%, 100% { transform: translateX(480px); opacity: 0; }
}
@keyframes rare-alarms-ratio { 0%, 72% { opacity: 0; } 76%, 100% { opacity: 1; } }
${[...new Set(alarms.map(({ x }) => x))]
  .map(
    (x) =>
      `@keyframes rare-alarms-${x} {0%,${percent(when(x))}%{opacity:0;transform:translate(var(--x),var(--y)) scale(.5)}${percent(when(x) + 0.002)}%{opacity:1;transform:translate(var(--x),var(--y)) scale(.5)}${percent(when(x) + fall)}%,100%{opacity:1;transform:none}}`,
  )
  .join("\n")}`,
} satisfies Explainer;
