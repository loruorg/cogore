import { BoardModel, boardSvg, createDocument } from "@cogore/board";
import type { BoardSnapshot, CorePack } from "@cogore/schema";
import { useEffect, useMemo, useRef, useState } from "react";
import { catalogOf } from "./content";

/**
 * A static picture of one board, drawn in the page theme (board colors are CSS tokens).
 * It draws at the width it gets on screen, so board text keeps its minimum size.
 */
export function MiniBoard({
  board,
  pack,
  label,
  priceTable,
}: {
  board: BoardSnapshot;
  pack: CorePack;
  label: string;
  /** The duel level's price table, so host zones show their monthly price. */
  priceTable?: string | undefined;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const node = host.current;
    if (!node) return;
    const observer = new ResizeObserver(([entry]) => {
      const next = Math.round((entry?.contentRect.width ?? 0) / 20) * 20;
      if (next > 0) setWidth(next);
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const svg = useMemo(() => {
    if (!width) return "";
    const doc = createDocument(board);
    const model = new BoardModel(doc, catalogOf(pack));
    try {
      const prices = pack.prices[priceTable ?? board.priceTable ?? ""]?.items;
      return boardSvg(model, width, Math.round((width * 5) / 8), {
        padding: 16,
        ...(prices ? { prices } : {}),
      }).svg;
    } catch {
      return "";
    } finally {
      model.destroy();
      doc.destroy();
    }
  }, [board, pack, width, priceTable]);
  return (
    <div
      ref={host}
      className="duel-mini"
      role="img"
      aria-label={label}
      // biome-ignore lint/security/noDangerouslySetInnerHtml: boardSvg escapes every label and attribute.
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}
