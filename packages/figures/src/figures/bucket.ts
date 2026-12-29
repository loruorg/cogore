import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { BUCKET, BUCKET_LAYOUT as L } from "../models/bucket";
import { can, chip, crystal, disc, rect } from "../parts";
import { el } from "../svg";
import { bench, entry, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 520;

/** Tokens in the static frame: the bucket is nearly empty under a steady stream of guesses. */
export const BUCKET_STILL = 1;

/**
 * A token bucket on a board: guesses come in at a network cage, the limiter chip holds up
 * to five tokens in a well on its top, a crystal clock puts tokens back, and the account
 * service sits behind it. A guess with no token turns back.
 */
export function bucketFigure(label: string): BuiltFigure {
  const { board, limiter, auth, lanes, tokens, clock } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 12);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [160, 80],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, lanes.guess],
            [limiter.x - 3.2, lanes.guess],
          ],
          [
            [limiter.x - 3.2, lanes.answer],
            [33.2, lanes.answer],
          ],
          [
            [limiter.x + limiter.w + 3.2, lanes.answer],
            [auth.x - 3.2, lanes.answer],
          ],
          [
            [clock.x + 5, clock.y],
            [clock.x + 5, limiter.y + limiter.d + 3.2],
          ],
        ],
        z,
      ) + el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 40, [lanes.guess, lanes.answer]);
  chip(scene, {
    ...limiter,
    z: TOP,
    h: 4,
    cut: 2.5,
    legs: { x0: [lanes.guess, lanes.answer], x1: [lanes.answer], y1: [clock.x + 5] },
    mark: true,
    print: (z) =>
      el("path", {
        class: "pocket",
        d: rect(
          cam,
          tokens.x - 3,
          tokens.y - 3,
          BUCKET.burst * (tokens.size + tokens.gap) + 4.4,
          tokens.size + 6,
          z,
          1.5,
        ),
      }) +
      Array.from({ length: BUCKET.burst }, (_, i) =>
        el("path", {
          class: "pd token",
          "data-token": i,
          "data-on": i < BUCKET_STILL ? "" : undefined,
          d: disc(
            cam,
            tokens.x + tokens.size / 2 + i * (tokens.size + tokens.gap),
            tokens.y + tokens.size / 2,
            tokens.size / 2,
            z,
            12,
          ),
        }),
      ).join("") +
      el("path", {
        class: "fx-lamp",
        "data-k": "lamp",
        "data-state": "hot",
        d: rect(cam, limiter.x + limiter.w - 10, limiter.y + limiter.d - 9, 4, 2.6, z),
      }),
  });
  crystal(scene, clock.x, clock.y, TOP);
  scene.part({ "data-k": "auth" }, (part) =>
    server(part, { ...auth, legs: { x0: [lanes.answer], x1: [44, 60] } }),
  );
  can(scene, 136, 18, 4.5, TOP, 10);
  scatter(scene, [
    [48, 20, "x"],
    [48, 84, "x"],
    [130, 92, "x"],
  ]);
  return figureSvg("bucket", scene, W, H, label);
}
