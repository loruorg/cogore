import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  backupPads,
  barCell,
  RESTORE_LAYOUT as L,
  lastBackup,
  minuteCell,
  RESTORE,
  restoreLanes,
} from "../models/restore";
import { can, chip, rect } from "../parts";
import { el } from "../svg";
import { bench, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Recovery on a board: a database, a backup vault, a backup lane and a wide restore lane, and
 * a ruler of one hour along the front with one cell per minute and a gold pad at each backup.
 * The still frame is the end of a restore after a loss at minute 59: the minutes since the
 * last backup are hot (lost), the database is whole again.
 */
export function restoreFigure(label: string): BuiltFigure {
  const { board, db, vault, ruler } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const lanes = restoreLanes();
  const interval = RESTORE.intervals[RESTORE.start];
  const last = lastBackup(interval);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [92, 58],
    print: (z) =>
      traces(cam, [lanes.backup], z, "tr-thin") +
      traces(cam, [lanes.restore], z) +
      Array.from({ length: RESTORE.minutes }, (_, m) => {
        const c = minuteCell(m);
        const lost = m >= last && m <= RESTORE.lossMinute;
        return el("path", {
          class: "mn",
          "data-mn": m,
          "data-on": lost ? undefined : "",
          "data-bad": lost ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z),
        });
      }).join("") +
      backupPads()
        .map((m) => {
          const c = minuteCell(Math.min(m, RESTORE.minutes - 1));
          const x = m >= RESTORE.minutes ? c.x + c.w + 0.6 : c.x;
          return el("path", {
            class: "bk",
            "data-bk": m,
            "data-on": m % interval === 0 ? "" : undefined,
            d: rect(cam, x - 0.9, ruler.y - 4, 1.8, 3, z, 0.3),
          });
        })
        .join("") +
      Array.from({ length: RESTORE.cells }, (_, i) => {
        const c = barCell(i);
        return el("path", {
          class: "rs",
          "data-bar": i,
          "data-on": "",
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.4),
        });
      }).join("") +
      el("g", { "data-k": "marks" }),
  });
  scene.part({ "data-k": "db" }, (part) =>
    server(part, {
      ...db,
      legs: { x1: [L.backup, L.restore] },
      crack: true,
    }),
  );
  chip(scene, {
    ...vault,
    z: TOP,
    h: 6,
    cut: 3,
    material: "metal",
    legs: { x0: [L.backup, L.restore] },
    print: (z) =>
      Array.from({ length: RESTORE.cells }, (_, i) =>
        el("path", {
          class: "rs",
          "data-vault": i,
          "data-on": i < 6 ? "" : undefined,
          d: rect(
            cam,
            vault.x + 8 + (i % 5) * 9,
            vault.y + 12 + Math.floor(i / 5) * 14,
            7,
            11,
            z,
            0.6,
          ),
        }),
      ).join(""),
  });
  can(scene, 112, 14, 4.5, TOP, 10);
  scatter(scene, [
    [80, 64, "x"],
    [190, 100, "x"],
    [8, 70, "y"],
  ]);
  return figureSvg("restore", scene, W, H, label);
}
