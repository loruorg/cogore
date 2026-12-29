// Decode real browser IndexedDB updates in tests. This is not a board package export.
import * as Y from "yjs";
import { simulationSnapshot } from "./document";

export function storedBoard(updates: number[][]) {
  const doc = new Y.Doc();
  try {
    for (const bytes of updates) Y.applyUpdate(doc, new Uint8Array(bytes));
    return simulationSnapshot(doc);
  } finally {
    doc.destroy();
  }
}
