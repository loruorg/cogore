import { assess, done, fixed, reset, step, tools, type World } from "./model";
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
  rows,
  snapshot,
  svg,
  target,
} from "./view";

function receipt(w: World, hidden: boolean) {
  const known = hidden ? w.duplicate : w.known;
  const charge = (id: "A" | "B") => {
    const back = w.refunded === id;
    const state = known ? (known === id ? "Duplicate" : "Original") : "Unknown";
    return `<div data-charge><strong>${id}</strong><div>${back ? "Refunded" : "24 USD"}<small ${known === id ? (back ? "data-refunded" : "data-error") : ""}>${state}</small></div></div>`;
  };
  const path = `M1 0H149V165${rows(10, (i) => `l-7.4 ${i % 2 ? -6 : 6} -7.4 ${i % 2 ? 6 : -6}`)}Z`;
  return `<div><b>${hidden ? "Hidden ledger" : "Agent view"}</b><div data-slip>${svg(150, 172, hidden ? "Actual charges" : "Tool results", `<path d="${path}" fill="var(--mask-sunken)"/>`)}${charge("A")}${charge("B")}<div data-code aria-hidden="true">${rows(35, (i) => `<i style="width:${((i * i + 2 * i) % 5) + 1}px"></i>`)}</div></div></div>`;
}
export function picture(w: World, live = false) {
  const calls = rows(
    3,
    (i) =>
      `<div ${i + 1 === w.calls.length ? "data-recent" : ""}>${svg(96, 30, `Call ${i + 1}`, line(i ? 0 : 48, 15, i === 2 ? 48 : 96, 15, dim, 3) + dot(48, 15, 10, w.calls[i] ? ink : dim) + (w.calls[i] ? dot(48, 15, 4, base) : ""))}${w.calls[i] ?? `Call ${i + 1}`}</div>`,
  );
  const art = `<div data-slips>${receipt(w, false)}${receipt(w, true)}</div><div data-trace>${calls}</div>`;
  return (
    frame(
      "lab-environment-loop-scene",
      art,
      metrics(
        ["Ticket", w.closed ? "Closed" : "Open"],
        ["Calls", `${w.calls.length} / 3`],
        ["Reward", fixed(w) ? "+1" : "0"],
      ),
      `<span style="color:${done(w) ? (fixed(w) ? good : bad) : ink}">${done(w) ? (fixed(w) ? "✓ " : "× ") : ""}</span>${assess(w)}`,
      fixed(w),
    ) +
    (live
      ? `<div data-ticket-tools>${tools.map((t, i) => target(true, String(i), t, t, done(w) ? "disabled" : "")).join("")}</div>`
      : "")
  );
}
export const still = () =>
  snapshot(
    picture(step(reset(), "Inspect")),
    "The first call reveals the duplicate. A refund for B and a close call earn one point. A close call alone earns zero.",
  );
