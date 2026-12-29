import { expect, type Page } from "@playwright/test";
import { createDocument, exportDocument } from "../../../packages/board/src/doc/document";
import type { BoardSnapshot } from "../../../packages/schema/src/index";
import {
  activate,
  type InputMethod,
  nextQueueStage,
  queueMessages,
  queueReference,
  queueStage,
  queueWords,
  testQueue,
} from "./work-queue";

export async function importQueueV2(page: Page, board: BoardSnapshot) {
  const doc = createDocument(board);
  let text: string;
  try {
    text = JSON.stringify(exportDocument(doc));
  } finally {
    doc.destroy();
  }
  await page.getByLabel(queueMessages()["board.importFile"], { exact: true }).setInputFiles({
    name: "queue.cogore",
    mimeType: "application/json",
    buffer: Buffer.from(text),
  });
  await expect(page.locator(".board-status")).toHaveText(queueMessages()["board.imported"]);
}
export async function selectQueueV2Part(page: Page, id: string, method: InputMethod = "pointer") {
  const words = queueMessages();
  await activate(page.getByRole("button", { name: words["board.parts"], exact: true }), method);
  const panel = page.getByRole("complementary", { name: words["board.boardParts"], exact: true });
  await activate(panel.locator(`[data-part-id="${id}"]`), method);
}
export async function inspectQueueV2Part(page: Page, id: string) {
  await selectQueueV2Part(page, id);
  await page.getByRole("button", { name: queueMessages()["board.inspect"], exact: true }).click();
  return page.getByRole("complementary", { name: queueMessages()["board.inspector"], exact: true });
}
export async function connectQueueV2(
  page: Page,
  from: string,
  to: string,
  output: string,
  input: string,
  method: InputMethod = "pointer",
) {
  const words = queueMessages();
  await selectQueueV2Part(page, from, method);
  await activate(
    page
      .locator(".board-bottom")
      .getByRole("button", { name: words["board.connect"], exact: true }),
    method,
  );
  const parts = page.getByRole("complementary", { name: words["board.boardParts"], exact: true });
  await activate(parts.locator(`[data-part-id="${to}"]`), method);
  const ports = page.getByRole("complementary", { name: words["board.connect"], exact: true });
  const choice = ports.locator(`input[type="radio"][value="${output}:${input}:http2"]`);
  if (method === "keyboard") await choice.press("Space");
  else await choice.check();
  await activate(ports.getByRole("button", { name: words["board.connect"], exact: true }), method);
  await expect(page.locator(".board-status")).toHaveText(words["board.connected"]);
  await page
    .getByRole("complementary")
    .getByRole("button", { name: words["board.closePanel"], exact: true })
    .click();
}

export async function passAccountQueueV2Stages(page: Page, first: number, last: number) {
  for (let index = first; index <= last; index++) {
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), `s${index}`).title,
    );
    await importQueueV2(page, queueReference);
    await testQueue(page, true);
    await nextQueueStage(page);
  }
}
