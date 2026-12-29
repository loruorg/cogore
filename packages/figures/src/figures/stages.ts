import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2 } from "../iso";
import {
  PACKAGE,
  packStages,
  STAGES_EXAMPLE,
  type StagesData,
  sourceStub,
  stageRoute,
  stagesData,
} from "../models/stages";
import { board, trace } from "../parts";
import { el } from "../svg";
import { TOP } from "./common";
import { edgePoint, shapePart } from "./kit4";

/** Page data of the strip: the stages, and `thumb` for a small static picture. */
export interface StagesInput {
  data: StagesData;
  thumb?: boolean;
}

export function stagesInput(input: unknown): StagesInput {
  const value = input as Partial<StagesInput> | undefined;
  if (value?.data?.parts) return { data: value.data, thumb: Boolean(value.thumb) };
  return { data: stagesData(STAGES_EXAMPLE) };
}

/** The plan route of a link, edge to edge. */
export function linkRoute(data: StagesData, from: string, to: string): Vec2[] {
  const a = data.parts.find((part) => part.id === from);
  const b = data.parts.find((part) => part.id === to);
  if (!a || !b) return [];
  const start = edgePoint(a.shape, a.x, a.y, [b.x, b.y]);
  const end = edgePoint(b.shape, b.x, b.y, [a.x, a.y]);
  return stageRoute(start, end);
}

/**
 * A staged challenge as a board: each given part where the board puts it, the given links
 * as copper, and a stub at each traffic source. The still frame is the last stage: every
 * part placed. The live code steps through the stages; parts of a later stage lift away.
 */
export function stagesFigure(label: string, input?: unknown): BuiltFigure {
  const { data, thumb } = stagesInput(input);
  const W = thumb ? 300 : 520;
  const last = data.stages.length - 1;
  const extremes = corners(0, 0, data.w, data.d, 0, TOP + 9);
  const view = { pad: thumb ? 4 : 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const print = (z: number) => {
    let text = "";
    data.links.forEach((link, i) => {
      const route = linkRoute(data, link.from, link.to);
      if (route.length)
        text += el("path", {
          class: "tr",
          "data-link": i,
          "data-st": link.stage,
          "data-from": thumb ? undefined : data.parts.findIndex((part) => part.id === link.from),
          "data-to": thumb ? undefined : data.parts.findIndex((part) => part.id === link.to),
          d: trace(cam, route, z),
        });
    });
    if (!thumb)
      data.parts.forEach((part, i) => {
        if (part.source)
          text += el("path", {
            class: "tr",
            "data-stub": i,
            "data-st": part.stage,
            d: trace(cam, sourceStub(part), z),
          });
      });
    return thumb ? text : `${text}${el("g", { "data-k": "marks" })}`;
  };
  board(scene, {
    x: 0,
    y: 0,
    w: data.w,
    d: data.d,
    z: TOP,
    thick: 3,
    cut: 6,
    holes: thumb ? 0 : 7,
    stand: thumb ? 0 : 6,
    print,
  });
  data.parts.forEach((part, i) => {
    const failed = part.fails.includes(last);
    scene.part(
      {
        "data-k": `p-${i}`,
        "data-st": part.stage,
        "data-fails": part.fails.length ? part.fails.join(" ") : undefined,
        "data-state": failed ? "failed" : undefined,
      },
      (inner) => shapePart(inner, part.shape, part.x, part.y, { lean: Boolean(thumb) }),
    );
  });
  return figureSvg("stages", scene, W, H, label, scene.render(), thumb ? "fx-thumb" : "", {
    "data-stages": packStages(data),
  });
}

/** The package size, for the live code that puts marks at a part's edge. */
export { PACKAGE };
