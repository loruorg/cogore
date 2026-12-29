import { diagram, label } from "../kit/diagram";
import { percent } from "../kit/format";
import { example, goodput, optimum, uptime } from "./model";
export const pos = (minute: number) => 8 + (minute * 304) / 240;
export function view(work: number, nodes: number, print = false) {
  const { spans, lost } = example(work);
  const best = optimum(nodes),
    share = goodput(work, nodes);
  let art = label(5, 16, "Unsaved work", "start") + label(315, 16, `${lost} min lost`, "end");
  const level = (mins: number) => 170 - (mins * 110) / Math.max(work, 40);
  for (const { start, end, kind } of spans) {
    const left = pos(start),
      right = pos(end),
      h = level(end - start);
    if (kind === "restart") {
      art += `<rect x="${left}" y="170" width="${right - left}" height="7" fill="var(--hot)"/>`;
      continue;
    }
    if (kind === "save") {
      art += `<path d="M${left} ${level(work)}V170" stroke="var(--silk)" stroke-width="1.2"/>`;
      continue;
    }
    const ink = kind === "lost" ? "var(--hot)" : "var(--silk)";
    art += `<path d="M${left} 170L${right} ${h}V170Z" fill="${ink}" opacity="${kind === "lost" ? 0.44 : 0.16}"/><path d="M${left} 170L${right} ${h}" stroke="${ink}" stroke-width="1.8"/>`;
  }
  for (const t of [71, 164]) {
    art += `<path d="M${pos(t)} 47V177" stroke="var(--hot)" stroke-width="1.5" stroke-dasharray="3 4"/><path d="M${pos(t) - 5} 34l10 10m-10 0l10 -10" stroke="var(--hot)" stroke-width="2.5"/>`;
  }
  for (const t of [0, 60, 120, 180, 240])
    art += label(
      pos(t),
      205,
      t === 0 ? "0 min" : t,
      t === 0 ? "start" : t === 240 ? "end" : "middle",
      "var(--silk-muted)",
    );
  // A failure can occur before the first planned save.
  if (work > 71)
    art += `<path d="M${pos(71)} ${level(71)}L${pos(work)} ${level(work)}" stroke="var(--silk-muted)" stroke-dasharray="3 4"/>`;
  art += `<g data-travel="save"><circle cx="${Math.max(11, pos(work))}" cy="${level(work)}" r="10" stroke="var(--mask-raised)" stroke-width="2"/><path d="M${Math.max(11, pos(work)) - 2} ${level(work) - 4}v8m4 -8v8" stroke="var(--mask-raised)" stroke-width="1.6"/></g>`;
  return diagram(
    "failure-goodput",
    art,
    `Work since last save. Failures at minutes 71 and 164 lose ${lost} minutes in this example.`,
    [
      ["Interval", `${work} min`],
      ["Mean uptime", `${Math.round(uptime(nodes))} min`],
      ["Goodput", percent(share, 2)],
    ],
    `${work === best ? "Best whole minute." : work < best ? "Save less often." : "Save more often."} Each save takes 1 min. Restart takes 3 min. Goodput is a long-run average.`,
    work === best,
    print
      ? "Each node runs for two years on average. At 4,096 nodes, mean uptime is about 257 minutes. A save after 22 minutes of work gives the best expected goodput. Crosses mark two example failures."
      : "",
  );
}
export const still = () => view(22, 4096, true);
