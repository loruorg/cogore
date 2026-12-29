import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { brokerCell, OUTBOX_LAYOUT as L, OUTBOX, outboxLanes, tableCell } from "../models/outbox";
import { can, chip, rect } from "../parts";
import { onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Transactions on a board: a service, a database whose top shows the orders table and the
 * outbox table, a publisher and a message broker. The still frame is the end of a run with
 * the outbox: every order row has its event, every event row is sent.
 */
export function outboxFigure(label: string): BuiltFigure {
  const { board, service, db, publisher, broker } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const lanes = outboxLanes();
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, 80],
    print: (z) =>
      traces(cam, [lanes.in, lanes.commit, lanes.read, lanes.feed], z) +
      traces(cam, [lanes.direct], z, "tr-thin") +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 37, [L.in]);
  scene.part({ "data-k": "service" }, (part) =>
    server(part, { ...service, legs: { x0: [L.in], x1: [L.commit], y1: [L.directX] } }),
  );
  const rows = (side: 0 | 1, z: number) =>
    Array.from({ length: OUTBOX.orders }, (_, k) => {
      const c = tableCell(side, k);
      return el("path", {
        class: side ? "ev" : "row",
        [side ? "data-ev" : "data-row"]: k,
        "data-on": side ? undefined : "",
        "data-done": side ? "" : undefined,
        d: rect(cam, c.x, c.y, c.w, c.d, z, 0.6),
      });
    }).join("");
  scene.part({ "data-k": "db" }, (part) =>
    chip(part, {
      ...db,
      z: TOP,
      h: 5,
      cut: 3.5,
      legs: { x0: [L.commit], x1: [L.read] },
      mark: true,
      print: (z) =>
        el("path", {
          class: "silk",
          d: onFloor(
            cam,
            [
              [db.x + 29.5, db.y + 5],
              [db.x + 29.5, db.y + db.d - 5],
            ],
            z,
          ),
        }) +
        rows(0, z) +
        rows(1, z),
    }),
  );
  scene.part({ "data-k": "publisher" }, (part) =>
    server(part, { ...publisher, legs: { x0: [L.read], y1: [L.feedX] } }),
  );
  chip(scene, {
    ...broker,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [L.direct], y0: [L.feedX] },
    print: (z) =>
      Array.from({ length: OUTBOX.orders }, (_, k) => {
        const c = brokerCell(k);
        return el("path", {
          class: "row",
          "data-msg": k,
          "data-on": "",
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.6),
        });
      }).join(""),
  });
  can(scene, 64, 100, 4.5, TOP, 10);
  scatter(scene, [
    [30, 16, "x"],
    [84, 100, "x"],
    [210, 50, "y"],
  ]);
  return figureSvg("outbox", scene, W, H, label);
}
