import { TOP } from "../figures/layouts";
import { project } from "../iso";
import { fill, num } from "../models/format";
import {
  RANKS_LAYOUT as L,
  padPlans,
  RANKS,
  rankOf,
  sameScore,
  slabs,
  yourColumn,
} from "../models/ranks";
import { pathOf } from "../svg";
import { attr, type Controller, follow, type Host, offset, slider } from "./core";

/**
 * The reader moves their own score with a drag, the arrow keys or a tap. Their bar grows or
 * shrinks by slabs and slides to its place in the row; the other bars make room. Bars with
 * equal scores share one gold pad, and the readout gives the shared rank.
 */
export default function ranksLive(host: Host): Controller {
  const you = host.find<SVGGElement>('[data-k="you"]');
  const bars = host.all<SVGGElement>('[data-k="bar"]');
  const slabEls = host.all<SVGGElement>("[data-slab]");
  const padLayer = host.find<SVGGElement>('[data-k="pads"]');
  const readout = host.root.querySelector<HTMLElement>("[data-fx-readout]");
  const template = readout?.dataset.template ?? "";
  const built = Number(you?.dataset.col ?? 0);
  const others = bars.map((bar) => Number(bar.dataset.col ?? 0));
  const parent = you?.parentNode ?? null;
  let reduced = host.reduced();
  let score: number = RANKS.start;
  let column = yourColumn(score);
  /** Where the reader's bar is drawn now, in columns (it slides). */
  let at = column;
  const shift = others.map(() => 0);
  const padsOf = (value: number) =>
    padPlans(value)
      .map(
        (pad) =>
          `<path class="${pad.shared ? "pd" : "pd-bare"}" d="${pathOf(
            pad.plan.map(([x, y]) => project(host.cam, [x, y, TOP])),
            true,
          )}"/>`,
      )
      .join("");
  let pads = padsOf(score);

  const place = () => {
    column = yourColumn(score);
    // Paint order follows the columns: the reader's bar goes before the first bar to its right.
    const after = bars.find(
      (_, i) => (others[i] ?? 0) - ((others[i] ?? 0) > built ? 1 : 0) >= column,
    );
    if (parent && you) {
      if (after && you.nextSibling !== after) parent.insertBefore(you, after);
      if (!after && parent.lastChild !== you) parent.appendChild(you);
    }
    const next = padsOf(score);
    if (next !== pads && padLayer) {
      padLayer.innerHTML = next;
      pads = next;
    }
  };
  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: RANKS.min,
    max: RANKS.max,
    step: RANKS.step,
    value: score,
    text: (value) => num(value, host.locale),
    change: (value) => {
      score = value;
      place();
    },
  });

  return {
    tick(dt) {
      let settling = false;
      at = reduced ? column : follow(at, column, dt, 0.12);
      if (at !== column) settling = true;
      attr(
        you,
        "transform",
        Math.abs(at - built) < 1e-3 ? null : offset(host.cam, [(at - built) * L.pitch, 0, 0]),
      );
      bars.forEach((bar, i) => {
        const rank = (others[i] ?? 0) - ((others[i] ?? 0) > built ? 1 : 0);
        const target = (rank >= column ? rank + 1 : rank) - (others[i] ?? 0);
        const value = reduced ? target : follow(shift[i] ?? 0, target, dt, 0.12);
        shift[i] = value;
        if (value !== target) settling = true;
        attr(
          bar,
          "transform",
          Math.abs(value) < 1e-3 ? null : offset(host.cam, [value * L.pitch, 0, 0]),
        );
      });
      const shown = slabs(score);
      slabEls.forEach((slab, s) => {
        attr(slab, "style", s < shown ? null : "display:none");
      });
      host.say(
        fill(template, {
          score: num(score, host.locale),
          rank: num(rankOf(score), host.locale),
          n: num(RANKS.others.length + 1, host.locale),
          same: num(sameScore(score), host.locale),
        }),
      );
      return settling;
    },
    motion(value) {
      reduced = value;
    },
    destroy() {
      control.release();
    },
  };
}
