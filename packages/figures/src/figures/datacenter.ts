import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2, Vec3 } from "../iso";
import { DC, DC_START, DC_LAYOUT as L, PLACEMENTS, rackX, rowLines } from "../models/datacenter";
import { rect } from "../parts";
import { chamfer, line3, onFloor, onSide } from "../solid";
import { el } from "../svg";

const W = 560;

type Cam = Parameters<typeof onSide>[0];

const front = (cam: Cam, at: number, u: number, v: number, w: number, h: number) =>
  onSide(cam, { axis: "y", at }, [
    [u, v],
    [u + w, v],
    [u + w, v + h],
    [u, v + h],
  ]);

/**
 * The datacenter floor: two rows of four racks. A busway over each row brings one power feed
 * (A for the back row, B for the front row) from its cabinet; a tray over the aisle brings the
 * network from the spine to the switch on each rack roof. The lit pads on a roof are the
 * database replicas in that rack.
 */
export function datacenterFigure(label: string): BuiltFigure {
  const { floor, rack } = L;
  const extremes = [
    ...corners(floor.x, floor.y, floor.x + floor.w, floor.y + floor.d, -4, 0),
    ...corners(L.spine.x, 6, 124, 84, 0, L.tray.z + 2),
  ];
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const placed = PLACEMENTS[DC_START] ?? [];

  // Raised floor tiles, and a label block like the silkscreen on a board.
  const tiles: Vec2[][] = [];
  for (let x = floor.x + 12; x < floor.x + floor.w; x += 12)
    tiles.push([
      [x, floor.y + 2],
      [x, floor.y + floor.d - 2],
    ]);
  for (let y = floor.y + 12; y < floor.y + floor.d; y += 12)
    tiles.push([
      [floor.x + 2, y],
      [floor.x + floor.w - 2, y],
    ]);
  scene.solid(chamfer(floor.x, floor.y, floor.w, floor.d, 6), -4, 4, {
    material: "plate",
    onTop:
      el("path", { class: "grid", d: tiles.map((points) => onFloor(cam, points, 0)).join("") }) +
      el("path", {
        class: "silk",
        d:
          onFloor(cam, chamfer(100, 76, 30, 14, 1.5), 0, true) +
          rect(cam, 103, 80, 14, 0.8, 0) +
          rect(cam, 103, 84, 22, 0.8, 0),
      }),
  });

  // The spine at the end of the aisle.
  const { spine } = L;
  scene.part({ "data-k": "spine" }, (part) =>
    part.solid(chamfer(spine.x, spine.y, spine.w, spine.d, 1), 0, spine.h, {
      material: "chip",
      onSides:
        Array.from({ length: 5 }, (_, k) =>
          el("path", {
            class: "hole",
            d: onSide(cam, { axis: "x", at: spine.x + spine.w }, [
              [spine.y + 2, spine.h - 8 - k * 4],
              [spine.y + spine.d - 2, spine.h - 8 - k * 4],
              [spine.y + spine.d - 2, spine.h - 6 - k * 4],
              [spine.y + 2, spine.h - 6 - k * 4],
            ]),
          }),
        ).join("") +
        el("path", {
          class: "fx-lamp",
          d: front(cam, spine.y + spine.d, spine.x + 2, spine.h - 6, 2.4, 1.6),
        }),
    }),
  );

  for (let row = 0; row < DC.rows; row++) {
    const lines = rowLines(row);
    const feed = L.feeds[row] ?? L.feeds[0];
    const fy = lines.bus - feed.d / 2;
    // The feed cabinet and its busway over the row, with a tap box on every rack roof.
    scene.part({ "data-k": `feed-${row}` }, (part) =>
      part.solid(chamfer(feed.x, fy, feed.w, feed.d, 1), 0, L.busZ + 4, {
        material: "plastic",
        onSides:
          [0, 1, 2]
            .map((k) =>
              el("path", { class: "bay", d: front(cam, fy + feed.d, feed.x + 3, 8 + k * 6, 8, 4) }),
            )
            .join("") +
          el("path", {
            class: "fx-lamp",
            "data-lamp": "",
            d: front(cam, fy + feed.d, feed.x + 3, 30, 3, 2),
          }),
      }),
    );
    scene.part({ "data-k": `bus-${row}` }, (part) =>
      part.solid(chamfer(rackX(0) - 4, lines.bus - 1.6, feed.x - rackX(0) + 4, 3.2), L.busZ, 2.4, {
        material: "copper",
      }),
    );
    const hangers: Vec3[][] = [];
    for (let k = 0; k < DC.racks; k++) {
      const x = rackX(k);
      const holds = placed.filter((slot) => slot.row === row && slot.rack === k).length;
      let units = "";
      for (let u = 0; u < L.units; u++)
        units += el("path", {
          class: "bay",
          d: front(cam, lines.y0 + rack.d, x + 2.5, L.unitZ + u * L.unitH, rack.w - 5, L.unitH - 1),
        });
      const pads = [0, 1, 2]
        .map((i) =>
          el("path", {
            class: "rep",
            "data-slot": i,
            "data-on": i < holds ? "" : undefined,
            d: rect(cam, x + 1.6 + i * 5.2, lines.pads, 4.4, 4.4, rack.h, 0.6),
          }),
        )
        .join("");
      scene.part({ "data-k": `rack-${row}-${k}` }, (part) => {
        part.solid(chamfer(x, lines.y0, rack.w, rack.d, 0.8), 0, rack.h, {
          material: "chip",
          onSides: units,
          onTop: pads,
        });
        // The top-of-rack switch on the roof, ports to the front, its lamp on top.
        part.solid(chamfer(x + 1.6, lines.tor - 2.4, rack.w - 3.2, 4.8, 0.6), rack.h, 2.4, {
          material: "plastic",
          onSides: Array.from({ length: 6 }, (_, p) =>
            el("path", {
              class: "hole",
              d: front(cam, lines.tor + 2.4, x + 3 + p * 2, rack.h + 0.6, 1.2, 1.2),
            }),
          ).join(""),
          onTop: el("path", {
            class: "fx-lamp",
            "data-lamp": "",
            d: rect(cam, x + 3, lines.tor - 1.2, 2.6, 2, rack.h + 2.4),
          }),
        });
        part.solid(chamfer(x + 7, lines.bus - 2.4, 5, 4.8, 0.6), rack.h, 3, {
          material: "plastic",
        });
      });
      hangers.push([
        [x + 9.5, lines.bus, L.busZ],
        [x + 9.5, lines.bus, rack.h + 3],
      ]);
    }
    scene.push(
      {
        x0: rackX(0),
        x1: rackX(3) + rack.w,
        y0: lines.bus,
        y1: lines.bus,
        z0: rack.h + 3,
        z1: L.busZ,
      },
      el("path", { class: "cord", d: hangers.map((points) => line3(cam, points)).join("") }),
    );
  }

  // The network tray over the aisle, a cross run per column, and a drop to every switch.
  const tz = L.tray.z;
  const last = rackX(DC.racks - 1) + L.tray.dx;
  scene.solid(chamfer(spine.x + 4, L.tray.y - 2, last + 2 - spine.x - 4, 4), tz, 1, {
    material: "metal",
    sides: "body",
  });
  const ya = rowLines(0).tor;
  const yb = rowLines(1).tor;
  const drops: Vec3[][] = [
    [
      [spine.x + 6, spine.y + 6, spine.h],
      [spine.x + 6, spine.y + 6, tz],
    ],
  ];
  for (let k = 0; k < DC.racks; k++) {
    const cx = rackX(k) + L.tray.dx;
    scene.solid(chamfer(cx - 1.4, ya - 1.4, 2.8, yb - ya + 2.8), tz + 1, 0.8, {
      material: "metal",
      sides: "body",
    });
    for (const y of [ya, yb])
      drops.push([
        [cx, y, tz + 1],
        [cx, y, rack.h + 2.4],
      ]);
  }
  scene.push(
    { x0: spine.x, x1: last, y0: ya, y1: yb, z0: rack.h + 2.4, z1: tz },
    el("path", { class: "cable", d: drops.map((points) => line3(cam, points)).join("") }),
    1,
  );
  scene.push(
    {
      x0: floor.x,
      x1: floor.x + floor.w,
      y0: floor.y,
      y1: floor.y + floor.d,
      z0: tz + 3,
      z1: tz + 3,
    },
    el("g", { "data-k": "marks" }),
    2,
  );
  return figureSvg("datacenter", scene, W, H, label);
}
