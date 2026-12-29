import {
  bad,
  base,
  dim,
  dot,
  frame,
  good,
  ink,
  line,
  metrics,
  pct,
  snapshot,
  svg,
} from "../environment-loop/view";
import { initial, links, nodes, type Point, recall, search } from "./model";
export function picture(q: Point, hops: number, width: number) {
  const s = search(q, hops, width);
  const edges = links
    .map(([a, b]) => {
      const p = nodes[a],
        r = nodes[b];
      return p && r
        ? line(
            p.x,
            p.y,
            r.x,
            r.y,
            s.expanded.includes(a) || s.expanded.includes(b) ? ink : dim,
            2.4,
          )
        : "";
    })
    .join("");
  const points = nodes
    .map(({ x, y }, i) => {
      const color = i === s.exact ? good : i === s.best ? bad : s.seen.has(i) ? ink : dim;
      return (
        (i === s.exact || i === s.best ? dot(x, y, 13, color) + dot(x, y, 10, base) : "") +
        dot(x, y, 7, color) +
        (s.expanded.includes(i) ? "" : dot(x, y, 3, base))
      );
    })
    .join("");
  const here = nodes[s.expanded.at(-1) ?? 0];
  const cursor = here
    ? `<circle data-travel="hop" cx="${here.x}" cy="${here.y}" r="16" stroke="${ink}" stroke-width="2" fill="none"/>`
    : "";
  const query = `<g transform="translate(${q.x} ${q.y})"><circle r="12" fill="${base}" stroke="${ink}" stroke-width="2"/><path d="M-9 0H9M0 -9V9" stroke="${base}" stroke-width="6"/><path d="M-9 0H9M0 -9V9" stroke="${ink}" stroke-width="3"/></g>`;
  const diagram = svg(
    306,
    215,
    "A cross marks the query. Rings mark the best result and the exact target.",
    edges + points + cursor + query,
  );
  const art = `<div data-drag>${diagram}</div><div data-caption>+ Query · <span style="color:${good}">◎ Exact</span> · ${s.hit ? "Match" : `<span style="color:${bad}">◎ Found</span>`} · ${s.expanded.length} ${s.expanded.length === 1 ? "hop" : "hops"}</div>`;
  const note =
    s.hit && recall(hops, width) <= 0.9
      ? "One match. Keep four paths and walk the graph to improve recall."
      : s.hit
        ? "✓ The result matches a full scan. Recall counts matches across 100 fixed queries."
        : !s.fringe.length
          ? "The search ran out of paths. Keep more candidates and try again."
          : "Start at the left. Each hop opens one vector and checks its neighbors. Keep more paths to avoid a dead end.";
  return frame(
    "lab-graph-search-scene",
    art,
    metrics(
      ["Hop limit", hops],
      ["Checked", `${s.seen.size} / 14`],
      ["Recall at 1", pct(recall(hops, width))],
    ),
    note,
    s.hit && recall(hops, width) > 0.9,
  );
}
export const still = () =>
  snapshot(
    picture(initial, 5, 1),
    "Only the closest candidate stays in the queue. The search takes the middle branch and stops. A wider queue keeps the route around the top.",
  );
