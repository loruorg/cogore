// This input is used by browser tests. It is not part of the board exports.
import type { BoardSnapshot } from "@cogore/schema";
import * as Y from "yjs";
import { createDocument, roots } from "../doc/document";

export function cachedTuneBypass(board: BoardSnapshot, levelId: string, seed: string): number[] {
  const input = structuredClone(board);
  input.parts.find((part) => part.id === "db")!.props.replicas = 1;
  const doc = createDocument(input, { levelId, seed });
  roots(doc).meta.set("tuneControls", { parts: { db: ["replicas"] }, connections: {} });
  const bytes = Array.from(Y.encodeStateAsUpdate(doc));
  doc.destroy();
  return bytes;
}
