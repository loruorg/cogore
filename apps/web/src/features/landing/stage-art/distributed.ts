import { block, cell, ease, film, line, times, to, tray } from "./kit";

const { part, picture } = film("distributed", 5.6);
const nodes = [
  [84, 32],
  [308, 32],
  [308, 160],
  [84, 160],
] as const;
/** The four parts of the sum have the same places in every node. */
const places = [
  [0, 0],
  [1, 0],
  [1, 1],
  [0, 1],
] as const;
const full = 3.45;
const reset = 4.8;

const spot = (node: number, piece: number) => {
  const [x, y] = nodes[node % 4] ?? [0, 0];
  const [column, row] = places[piece % 4] ?? [0, 0];
  return [x + 8 + column * cell, y + 8 + row * cell] as const;
};
/** In each round every node sends on the part that it got last. After three rounds all have all. */
const sent = times(3, (turn) =>
  times(4, (node) => {
    const piece = (node + 3 - turn) % 4;
    const [x, y] = spot(node, piece);
    const [fromX, fromY] = spot(node + 3, piece);
    const start = 0.45 + turn * 1;
    return block(
      x,
      y,
      "ink",
      part([
        [start, `${to(fromX - x, fromY - y)};opacity:0`, "step-end"],
        [start + 0.01, `${to(fromX - x, fromY - y)};opacity:1`, ease.land],
        [start + 0.75, `${to(0, 0)};opacity:1`],
        [reset, `${to(0, 0)};opacity:1`],
        [reset + 0.4, `${to(0, 0)};opacity:0`],
      ]),
    );
  }).join(""),
).join("");

/** Sums go around a ring until every node has the whole. */
export const distributed = picture(
  line("M172 76H308M352 120V160M308 204H172M128 160V120", 10, "line soft-line") +
    nodes
      .map(([x, y], node) => {
        const [blockX, blockY] = spot(node, node);
        return (
          tray(
            x,
            y,
            2,
            2,
            part([
              [full - 0.1, "transform:scale(1)", ease.out],
              [full + 0.08, "transform:scale(1.07)", ease.move],
              [full + 0.4, "transform:scale(1)"],
            ]),
          ) + block(blockX, blockY)
        );
      })
      .join("") +
    sent,
);
