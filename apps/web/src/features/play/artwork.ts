import { BoardModel, boardSvg, createDocument } from "@cogore/board";
import type { BuiltLevel, PartSpec, PriceTable } from "@cogore/schema";
import { initialAnswer } from "./PuzzleAnswer";
import { portraitBoard } from "./portrait";

/**
 * Build only. The given board of a level as static SVG: one wide picture and one tall
 * picture for phones held upright (the live board turns there too). Null for answer
 * puzzles and empty boards. With prices, host zones show their monthly price, as live.
 */
export function playArtwork(
  level: BuiltLevel,
  catalog: PartSpec[],
  prices?: PriceTable,
): string | null {
  if (initialAnswer(level) || level.spec.given.parts.length === 0) return null;
  const parts = new Map(catalog.map((part) => [part.id, part]));
  const draw = (board: BuiltLevel["spec"]["given"], width: number, height: number) => {
    const doc = createDocument(board);
    const model = new BoardModel(doc, parts, level.spec);
    try {
      return boardSvg(model, width, height, {
        padding: 32,
        ...(prices ? { prices: prices.items } : {}),
      }).svg;
    } finally {
      model.destroy();
      doc.destroy();
    }
  };
  const wide = draw(level.spec.given, 960, 600);
  // Path levels and daily boards keep their layout on phones (see Play.tsx).
  const tall =
    level.spec.lab?.kind === "path" ? null : draw(portraitBoard(level.spec.given), 390, 560);
  return `<div class="play-static-landscape">${wide}</div>${tall ? `<div class="play-static-portrait">${tall}</div>` : ""}`;
}
