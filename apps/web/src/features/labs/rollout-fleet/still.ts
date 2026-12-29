import {
  bad,
  base,
  dim,
  faint,
  frame,
  good,
  ink,
  line,
  metrics,
  pct,
  rows,
  snapshot,
  svg,
  target,
} from "../environment-loop/view";
import { gpus, perRack, pool } from "./model";

function rack(count: number, active: number) {
  const server = rows(4, (i) => {
    const y = 36 - i * 8;
    const on = count > i;
    return `<g transform="translate(0 ${y})"><path d="M3 10 23 2 52 10 32 19 3 10v6l29 9 20-9v-6" stroke="${base}" fill="${on ? ink : dim}"/><path d="M3 10 32 19V25L3 16Z" fill="${on ? faint : dim}"/>${active > i ? line(9, 15, 13, 16, base) : ""}</g>`;
  });
  return svg(56, 64, `${count} sessions enabled`, server);
}
export function picture(racks: number, ms: number, live = false) {
  const p = pool(racks, ms);
  const machines = rows(12, (i) =>
    target(
      live,
      String(i + 1),
      `Set ${(i + 1) * perRack} sessions`,
      rack(i < racks ? 4 : 0, p.active - i * 4),
      `data-rack aria-pressed="${i < racks}"`,
    ),
  );
  const processors = rows(
    gpus,
    (i) =>
      `<div><b>GPU ${i + 1}</b><span data-load>${rows(10, (n) => `<i style="--busy:${Math.min(1, Math.max(0, (1 - p.idle) * 10 - n))}"></i>`)}</span></div>`,
  );
  const art = `<div data-caption>12 racks · 4 sessions per rack · ${ms} ms per rollout</div><div data-pool>${machines}</div><div data-gpu>${processors}</div><div data-caption>Each GPU consumes 10 rollouts/s at full load.</div>`;
  return frame(
    "lab-rollout-fleet-scene",
    art,
    metrics(
      ["Sessions", p.sessions],
      ["Rollouts/s", Number(p.rate.toFixed(1))],
      ["GPU idle", pct(p.idle, 1)],
    ),
    p.idle > 0
      ? `<span style="color:${bad}">×</span> ${p.minimum > 12 ? "Even 12 racks fall short. Reduce the rollout time." : "The GPUs wait for work. Try a larger pool."}`
      : racks === p.minimum
        ? `<span style="color:${good}">✓</span> Smallest pool. All four GPUs run at full load with even arrivals.`
        : `The trainer limits output to 40 rollouts/s. ${Number(p.blocked.toFixed(1))} sessions wait on average. Remove a rack.`,
    !p.idle && racks === p.minimum,
  );
}
export const still = () =>
  snapshot(
    picture(3, 600),
    "Twelve sessions complete 12 ÷ 0.6 = 20 rollouts per second. The GPUs can use 40. With steady arrivals, six racks remove the wait.",
  );
