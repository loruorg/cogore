import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec3 } from "../iso";
import { RACK } from "../models/rack";
import { rect } from "../parts";
import { chamfer, line3, onFloor, onSide } from "../solid";
import { el } from "../svg";
import { RACK_LAYOUT as L } from "./layouts";

const W = 420;

const side = (
  cam: Parameters<typeof onSide>[0],
  face: { axis: "x" | "y"; at: number },
  u: number,
  v: number,
  w: number,
  h: number,
) =>
  onSide(cam, face, [
    [u, v],
    [u + w, v],
    [u + w, v + h],
    [u, v + h],
  ]);

/**
 * The Metal levels: a rack with eight servers, a top-of-rack switch and two power feeds.
 * Each server draws from both PDUs; cut feed A and feed B carries everything, until it
 * passes its limit and trips.
 */
export function rackFigure(label: string): BuiltFigure {
  const extremes: Vec3[] = [
    ...corners(-24, -14, 96, 130, -4, 0),
    ...corners(0, 0, 64, 100, 0, L.roof + 3),
  ];
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;

  // Floor tile with the two feed pads.
  scene.solid(chamfer(-24, -14, 120, 144, 6), -4, 4, {
    material: "plate",
    onTop:
      el("path", { class: "silk", d: onFloor(cam, chamfer(-18, -8, 108, 132, 4), 0, true) }) +
      el("path", { class: "tr-pour", d: rect(cam, 74, 0, 18, 14, 0, 2) }) +
      el("path", { class: "tr-pour", d: rect(cam, 74, 84, 18, 14, 0, 2) }) +
      el("path", { class: "pd", d: rect(cam, 78, 4, 6, 6, 0, 1) }) +
      el("path", { class: "pd", d: rect(cam, 78, 88, 6, 6, 0, 1) }),
  });

  // Plinth and the four posts with their unit holes.
  scene.solid(chamfer(0, 0, 60, 100, 2), 0, 4, { material: "chip" });
  const holes = (x: number) =>
    Array.from({ length: 17 }, (_, i) =>
      el("path", { class: "hole", d: side(cam, { axis: "y", at: 100 }, x + 1, 8 + i * 5, 1, 1) }),
    ).join("");
  for (const [x, y] of [
    [0, 0],
    [57, 0],
    [0, 96],
    [57, 96],
  ] as const)
    scene.solid(chamfer(x, y, 3, 4), 4, L.roof - 4, {
      material: "chip",
      ...(y === 96 ? { onSides: holes(x) } : {}),
    });

  // Servers: drive bays, a lamp and a network port on the front; vents on the side.
  for (let i = 0; i < L.servers; i++) {
    const z = L.serverZ(i);
    const front = { axis: "y" as const, at: 98 };
    const marks =
      [0, 1, 2, 3]
        .map((b) =>
          el("path", { class: "bay", d: side(cam, front, 24 + b * 8, z + 1.2, 6.6, 4.6) }),
        )
        .join("") +
      el("path", { class: "fx-lamp", "data-lamp": "", d: side(cam, front, 15, z + 2.5, 3, 2) }) +
      el("path", { class: "hole", d: side(cam, front, 5, z + 2, 3.5, 3) }) +
      [0, 1, 2]
        .map((v) =>
          el("path", {
            class: "silk",
            d: line3(cam, [
              [57, 30 + v * 12, z + 1.5],
              [57, 30 + v * 12, z + 5.5],
            ]),
          }),
        )
        .join("");
    scene.part(
      {
        "data-k": `server-${i}`,
        "data-heat": "",
        style: `--heat:${((RACK.startW / RACK.maxW) * 0.25).toFixed(2)}`,
      },
      (part) =>
        part.solid(chamfer(3, 6, 54, 92, 0.6), z, L.serverH, { material: "metal", onSides: marks }),
    );
  }

  // Top-of-rack switch with its ports.
  const ports = Array.from({ length: L.servers }, (_, j) =>
    el("path", {
      class: "hole",
      d: side(cam, { axis: "y", at: 98 }, 8 + j * 3.4, L.switchZ + 2.2, 2.4, 3.2),
    }),
  ).join("");
  scene.part({ "data-k": "switch" }, (part) =>
    part.solid(chamfer(3, 30, 54, 68, 0.6), L.switchZ, 7, {
      material: "plastic",
      onSides:
        ports +
        el("path", {
          class: "fx-lamp",
          d: side(cam, { axis: "y", at: 98 }, 46, L.switchZ + 3, 3, 2),
        }),
    }),
  );

  // Network cables down the front left, one per server.
  scene.push(
    { x0: 4, x1: 12, y0: 98.4, y1: 100, z0: 8, z1: L.switchZ + 5 },
    el("path", {
      class: "cable",
      d: Array.from({ length: L.servers }, (_, i) => line3(cam, L.net(i))).join(""),
    }),
  );

  // Power: the PDUs, the cords of every server and the feed cables to the floor.
  const outlets = (pdu: typeof L.pduA, face: number) =>
    Array.from({ length: L.servers }, (_, i) =>
      el("path", {
        class: "hole",
        d: side(cam, { axis: "y", at: face }, pdu.x + 1, L.serverZ(i) + 2.5, 2, 2.4),
      }),
    ).join("");
  scene.part({ "data-k": "pdu-a" }, (part) =>
    part.solid(chamfer(L.pduA.x, L.pduA.y, L.pduA.w, L.pduA.d, 0.6), 6, L.roof - 12, {
      material: "plastic",
      onSides: outlets(L.pduA, L.pduA.y + L.pduA.d),
    }),
  );
  scene.part({ "data-k": "pdu-b" }, (part) =>
    part.solid(chamfer(L.pduB.x, L.pduB.y, L.pduB.w, L.pduB.d, 0.6), 6, L.roof - 12, {
      material: "plastic",
    }),
  );
  scene.push(
    { x0: 57, x1: 61, y0: 10, y1: 88, z0: 8, z1: L.roof - 6 },
    el("path", {
      class: "cord",
      "data-feed": "a",
      d: Array.from({ length: L.servers }, (_, i) => line3(cam, L.cordA(i))).join(""),
    }) +
      el("path", {
        class: "cord",
        "data-feed": "b",
        d: Array.from({ length: L.servers }, (_, i) => line3(cam, L.cordB(i))).join(""),
      }),
  );
  scene.push(
    { x0: 62, x1: 80, y0: 6, y1: 8, z0: 0, z1: 0.3 },
    el("path", {
      class: "tr",
      "data-feed": "a",
      d: line3(cam, L.feedA),
      style: "stroke-width:2.6",
    }),
  );
  scene.push(
    { x0: 62, x1: 80, y0: 90, y1: 92, z0: 0, z1: 0.3 },
    el("path", {
      class: "tr",
      "data-feed": "b",
      d: line3(cam, L.feedB),
      style: "stroke-width:2.6",
    }),
  );

  // Top plate.
  scene.solid(chamfer(0, 0, 60, 100, 2), L.roof, 3, { material: "chip" });

  scene.push(
    { x0: -24, x1: 96, y0: -14, y1: 130, z0: L.roof + 4, z1: L.roof + 4 },
    el("g", { "data-k": "marks" }),
    2,
  );
  return figureSvg("rack", scene, W, H, label);
}
