import { expect, test } from "@playwright/test";
import type { BoardFile } from "../../packages/board/src/doc/schema";
import { boardFile, exportBoard } from "./support/a2-board-file";
import { addReplica, closeSettings, importBoard, sandboxWithPart } from "./support/a2-sandbox";
import { addBoardPart, boardParts } from "./support/boards";
import { observeRenderer, rendererCommand } from "./support/renderer-worker";
import { webglRendererFile } from "./support/webgl";

// Every case here checks the WebGL renderer (support/webgl.ts).
webglRendererFile();

/** The same board file with a new name on its part. Board files carry part names. */
function named(file: BoardFile, label: string): BoardFile {
  const copy = structuredClone(file);
  for (const node of Object.values(copy.snapshot.nodes))
    if (node.kind === "part") node.label = label;
  return copy;
}

test("a long label keeps its full text and the board remains editable", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const board = await sandboxWithPart(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  const file = await exportBoard(page);
  const status = page.getByRole("status", { name: "Board status" });
  const label = "Long service name ".repeat(7).slice(0, 120);
  await importBoard(page, named(file, label));
  await expect(status).toHaveText("Board imported.");
  // The model and the screen reader tree keep the full text. The board fits the drawn
  // title into the chip, so WebGL keeps drawing it.
  await expect(page.getByRole("treeitem")).toContainText(label.trim());
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await importBoard(page, named(file, "Orders API"));
  await expect(page.getByRole("treeitem")).toContainText("Orders API");
  // The board still takes edits.
  await addBoardPart(page, "Redis cache");
  await boardParts(page, 2);
  await boardFile(page, "Save");
  await expect(status).toHaveText("Board saved.");
  await page.reload();
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await boardParts(page, 2);
  await expect(page.getByRole("treeitem").filter({ hasText: "Orders API" })).toHaveCount(1);
  expect(errors).toEqual([]);
});

test("old label textures are reclaimed after many name changes", async ({ page }) => {
  test.setTimeout(90_000);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await observeRenderer(page);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const board = await sandboxWithPart(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  const file = await exportBoard(page);
  const input = page.getByLabel("Import board file", { exact: true });
  const last = await input.evaluate(async (input: HTMLInputElement, file) => {
    const part = Object.values(file.snapshot.nodes).find((node) => node.kind === "part");
    if (!part) throw new Error("The board file has no part.");
    // Each change names six parts. The text atlas fills, must reclaim the old names,
    // and must keep painting new names after that.
    // The chip can shorten a long label. Keep its unique part before the cut.
    const tag = (index: number) => `C${String(index).padStart(4, "0")}`;
    let reclaimed = -1;
    for (let i = 0; i < 400; i++) {
      if (reclaimed < 0 && window.rendererProof.stats.atlasResets > 0) reclaimed = i;
      if (reclaimed >= 0 && i >= reclaimed + 10) return i - 1;
      const copy = structuredClone(file);
      copy.snapshot.nodes = Object.fromEntries(
        Array.from({ length: 6 }, (_, index) => [
          `part${index}`,
          {
            ...part,
            // Two columns keep the names large enough to read on a phone.
            x: (index % 2) * 200,
            y: Math.floor(index / 2) * 130,
            z: String(index).padStart(8, "0"),
            label: `${tag(i * 6 + index)} Cache ${"x".repeat(50)}`,
          },
        ]),
      );
      const transfer = new DataTransfer();
      transfer.items.add(
        new File([JSON.stringify(copy)], "board.cogore.json", { type: "application/json" }),
      );
      input.files = transfer.files;
      input.dispatchEvent(new Event("change", { bubbles: true }));
      const painted = () =>
        Array.from({ length: 6 }, (_, index) => tag(i * 6 + index)).every((start) =>
          window.rendererProof.stats.paintedNames.some((name) => name.startsWith(start)),
        );
      const deadline = performance.now() + 5000;
      while (performance.now() < deadline && !painted())
        await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      if (!painted()) {
        const names = window.rendererProof.stats.paintedNames.slice(-6);
        throw new Error(`Missing labels for batch ${i}. Last labels: ${names.join(", ")}`);
      }
    }
    return -1;
  }, file);
  expect(last).toBeGreaterThan(0);
  expect(await page.evaluate(() => window.rendererProof.stats.atlasResets)).toBeGreaterThan(0);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await expect(
    page
      .getByRole("treeitem")
      .filter({ hasText: `C${String(last * 6 + 5).padStart(4, "0")} Cache x` }),
  ).toHaveCount(1);
  expect(errors).toEqual([]);
});

test("loss of the WebGL context keeps board controls and drawing usable", async ({ page }) => {
  await observeRenderer(page);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const board = await sandboxWithPart(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await rendererCommand(page, "lose-context");
  await expect(board).toHaveAttribute("data-renderer", "canvas");
  await addReplica(page, "API server");
  await expect(page.getByRole("treeitem")).toContainText("API server, 2 replicas");
  await closeSettings(page);
  const before = await board.screenshot();
  await board.dispatchEvent("wheel", { deltaX: 100, deltaY: 10, bubbles: true, cancelable: true });
  await expect.poll(async () => Buffer.compare(before, await board.screenshot())).not.toBe(0);
  expect(errors).toEqual([]);
});
