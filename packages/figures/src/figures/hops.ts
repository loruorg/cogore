import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  apiBox,
  HOPS_DEFAULT,
  HOPS_SETS,
  type HopsSet,
  HOPS_LAYOUT as L,
  legRoute,
  RULER,
  rulerLit,
  serviceY,
  total,
} from "../models/hops";
import { setAttrs, setRef } from "../models/sets";
import { rect, trace } from "../parts";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, server, TOP } from "./common";

const W = 520;

/**
 * Calls on a board: a client at the end of a long link, an API, and a column of services
 * that the API calls one by one, all at once, or in a chain. A ruler along the front fills
 * with the time the request takes, at one scale for every mode of the set.
 */
export function hopsFigure(label: string, input?: unknown): BuiltFigure {
  const ref = setRef(input, HOPS_SETS, HOPS_DEFAULT);
  const set = HOPS_SETS[ref.id] as HopsSet;
  const mode = set.modes[ref.mode] ?? (set.modes[set.modes.length - 1] as HopsSet["modes"][number]);
  const { board, service, ruler } = L;
  const api = apiBox(set);
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const n = set.services;
  const lit = rulerLit(set, total(mode));
  const print = (z: number) => {
    let text = el("path", { class: "tr", d: trace(cam, legRoute(set, -1, 0), z) });
    for (let s = 1; s <= n; s++) {
      const route = set.chain && s > 1 ? legRoute(set, s - 1, s) : legRoute(set, 0, s);
      text += el("path", {
        class: "tr",
        "data-svc": s,
        style: s <= mode.services ? undefined : "display:none",
        d: trace(cam, route, z),
      });
    }
    // The ruler: a silkscreen frame and one cell per step of time.
    const cw = (ruler.w - 4) / RULER;
    text += el("path", {
      class: "silk",
      d: onFloor(cam, chamfer(ruler.x - 2, ruler.y - 2, ruler.w + 4, ruler.d + 4, 1.5), z, true),
    });
    for (let k = 0; k < RULER; k++)
      text += el("path", {
        class: "rl",
        "data-rl": k,
        "data-on": k < lit ? "" : undefined,
        d: rect(cam, ruler.x + k * cw + 0.4, ruler.y, cw - 0.8, ruler.d, z, 0.3),
      });
    return text + el("g", { "data-k": "marks" });
  };
  bench(scene, { w: board.w, d: board.d, label: [12, 88], print });
  entry(scene, L.entry.x, L.entry.y, [L.lane]);
  scene.part({ "data-k": "api" }, (part) =>
    server(part, {
      ...api,
      legs: { x0: [L.lane], ...(n ? { x1: [L.lane] } : {}) },
    }),
  );
  for (let s = 1; s <= n; s++) {
    const y = serviceY(s, n);
    scene.part(
      { "data-k": `svc-${s}`, style: s <= mode.services ? undefined : "display:none" },
      (part) =>
        server(part, {
          x: service.x,
          y: y - service.d / 2,
          w: service.w,
          d: service.d,
          legs: { x0: [y], ...(set.chain ? { x1: [y - 4, y + 4] } : {}) },
          lid: false,
        }),
    );
  }
  scatter(scene, [
    [50, 20, "x"],
    [120, 100, "y"],
  ]);
  return figureSvg("hops", scene, W, H, label, scene.render(), "", setAttrs(ref));
}
