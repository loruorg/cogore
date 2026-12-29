import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { digit, NOTFOUND_LAYOUT as L, notfoundRoute } from "../models/notfound";
import { board, disc, trace } from "../parts";
import { onFloor } from "../solid";
import { el } from "../svg";
import { entry, server, TOP } from "./common";

const W = 520;

/**
 * A board snapped out of its panel. Requests come in at the connector and a router sends
 * them on three traces, but the traces run off at the broken edge, past a row of mouse
 * bites. The silkscreen says 404.
 */
export function notfoundFigure(label: string): BuiltFigure {
  const { board: b, bites, print } = L;
  const extremes = corners(0, 0, b.w, b.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const routes = L.lanes.map((_, i) => notfoundRoute(i));
  board(scene, {
    x: 0,
    y: 0,
    w: b.w,
    d: b.d,
    z: TOP,
    thick: 3,
    cut: 6,
    holes: 7,
    stand: 6,
    print: (z) => {
      let text = el("path", {
        class: "tr",
        d: routes.map((route) => trace(cam, route, z)).join(""),
      });
      for (let y = bites.from; y <= bites.to; y += bites.step)
        text += el("path", { class: "hole", d: disc(cam, bites.x, y, 1.6, z, 10) });
      const glyphs = (["4", "0", "4"] as const).flatMap((char, k) =>
        digit(char, print.x + k * (print.w + print.gap), print.y, print.w, print.d),
      );
      text += el("path", {
        class: "silk silk-bold",
        d: glyphs.map((points) => onFloor(cam, points, z)).join(""),
      });
      return text + el("g", { "data-k": "marks" });
    },
  });
  entry(scene, L.entry.x, L.entry.y, [L.lanes[1]]);
  server(scene, {
    ...L.router,
    legs: { x0: [L.lanes[1]], x1: [...L.lanes] },
  });
  return figureSvg("notfound", scene, W, H, label);
}
