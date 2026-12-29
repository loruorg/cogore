import { expect, type Page } from "@playwright/test";
import { createDocument, exportDocument } from "../../../packages/board/src/doc/document";
import type { BoardSnapshot } from "../../../packages/schema/src/index";
import { type QuorumLevel, quorumFixture } from "./quorum-board";

/**
 * Import an authored Quorum design on the play page through the board file input. The play
 * page shows board messages on its own status line, under the side panel.
 */
export async function importQuorumDesign(
  page: Page,
  id: QuorumLevel,
  choice: "ref" | "naive" | "alt",
) {
  const board = quorumFixture(id, choice) as BoardSnapshot;
  const level = quorumFixture(id);
  const doc = createDocument(board, { levelId: id, seed: level.seed });
  const file = exportDocument(doc);
  doc.destroy();
  await page.getByLabel("Import board file", { exact: true }).setInputFiles({
    name: `${id}-${choice}.cogore.json`,
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
  await expect(page.locator(".play-status")).toHaveText("Board imported.");
  const tree = page.getByRole("tree", { name: "Board structure", exact: true });
  await expect(tree).toHaveAttribute("data-parts", String(board.parts.length));
  await expect(tree).toHaveAttribute("data-connections", String(board.connections.length));
  return board;
}
