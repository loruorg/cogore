import { BoardModel, boardSvg, createDocument, partName } from "@cogore/board";
import { type Messages, message } from "@cogore/i18n";
import type { BoardSnapshot, LevelSpec, PartSpec } from "@cogore/schema";

/**
 * Build only. The overview shows the given board, never a saved or solved board.
 * Queue role names are for the work-queue lab only (or no level); other boards use the part
 * names.
 */
export function challengeArtwork(
  board: BoardSnapshot,
  catalog: PartSpec[],
  messages: Messages,
  level?: LevelSpec,
) {
  const doc = createDocument(board);
  const model = new BoardModel(doc, new Map(catalog.map((part) => [part.id, part])));
  try {
    const names: Record<string, string> =
      !level || level.lab?.kind === "workQueue"
        ? {
            "client.web": message("challenge.workQueue.producer", messages),
            "queue.work": message("challenge.workQueue.queue", messages),
            "svc.worker": message("challenge.workQueue.worker", messages),
          }
        : {};
    const counts = new Map<string, number>();
    for (const part of board.parts) counts.set(part.type, (counts.get(part.type) ?? 0) + 1);
    return {
      // At overview scale, the renderer omits its fine labels. The caption
      // keeps the actual part names and counts readable in every locale.
      svg: boardSvg(model, 360, 216, {
        label: message("daily.preview", messages),
        zoom: 0,
        padding: 16,
      }).svg,
      parts: [...counts].map(([type, count]) => ({
        type,
        count,
        name: names[type] ?? partName(type),
      })),
    };
  } finally {
    model.destroy();
    doc.destroy();
  }
}
