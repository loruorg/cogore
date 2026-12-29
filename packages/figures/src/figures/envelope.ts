import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  ENVELOPE,
  envelopeRoutes,
  ENVELOPE_LAYOUT as L,
  recordCell,
  STILL_AGE,
  slotCells,
} from "../models/envelope";
import { can, chip, rect } from "../parts";
import { el } from "../svg";
import { bench, entry, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Envelope keys on a board: records enter a service with a cache of data keys (a gold key
 * cell and an age bar each). It seals the records itself and writes them to the store, where
 * each cell gets a gold seal. Now and then it asks the metal key service for a new data key.
 */
export function envelopeFigure(label: string): BuiltFigure {
  const { board, service, keys, store } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const r = envelopeRoutes();
  const on = ENVELOPE.start;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [10, 80],
    print: (z) =>
      traces(cam, [r.input, r.call, r.answer, r.write], z) + el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 40, [L.input]);
  chip(scene, {
    ...service,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [L.input], x1: [L.call, L.answer, L.write] },
    print: (z) =>
      Array.from({ length: ENVELOPE.slots }, (_, s) => {
        const slot = slotCells(s);
        const current = on && s === 0;
        return (
          el("path", {
            class: "dk",
            "data-dk": s,
            "data-on": current ? "" : undefined,
            d: rect(cam, slot.key.x, slot.key.y, slot.key.w, slot.key.d, z, 0.6),
          }) +
          Array.from({ length: ENVELOPE.ages }, (_, c) => {
            const a = slot.age(c);
            return el("path", {
              class: "age",
              "data-ag": `${s}-${c}`,
              "data-on": current && c < STILL_AGE ? "" : undefined,
              d: rect(cam, a.x, a.y, a.w, a.d, z, 0.4),
            });
          }).join("")
        );
      }).join(""),
  });
  // The key service: a metal package with a gold key pad. It heats when it throttles.
  scene.part({ "data-k": "keys", "data-heat": "" }, (part) =>
    chip(part, {
      ...keys,
      z: TOP,
      h: 6,
      cut: 2,
      material: "metal",
      legs: { x0: [keys.y + 10, keys.y + 18] },
      print: (z) =>
        el("path", { class: "pd", d: rect(cam, keys.x + 8, keys.y + 8, 14, 12, z, 1.5) }) +
        el("path", {
          class: "fx-lamp",
          "data-lamp": "",
          d: rect(cam, keys.x + keys.w - 7, keys.y + keys.d - 6, 4, 2.6, z),
        }),
    }),
  );
  chip(scene, {
    ...store,
    z: TOP,
    h: 5,
    cut: 3,
    legs: { x0: [store.y + 22] },
    print: (z) =>
      Array.from({ length: ENVELOPE.cells }, (_, k) => {
        const c = recordCell(k);
        return el("path", {
          class: "rec",
          "data-rec": k,
          "data-on": "",
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.6),
        });
      }).join(""),
  });
  can(scene, 30, 18, 4.5, TOP, 10);
  scatter(scene, [
    [200, 22, "y"],
    [118, 98, "x"],
  ]);
  return figureSvg("envelope", scene, W, H, label);
}
