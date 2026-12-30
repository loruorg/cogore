import { expect, type Page, test } from "@playwright/test";
import { firstLevelRects, fittedCamera, zoomLevel } from "./support/a1-play";
import { playAction } from "./support/c-board";
import { cacheTile, openFirstLevel } from "./support/first-level";

/** Drag the cache tile from the tray. `offset` moves the drop away from the API to database trace. */
async function dragCache(page: Page, { offset = 0, outside = false, guided = true } = {}) {
  await openFirstLevel(page);
  const board = page.getByRole("application", { name: "System board", exact: true });
  if (!guided) {
    await page.getByRole("button", { name: "Skip", exact: true }).click();
    await expect(page.locator(".coach-card")).toHaveCount(0);
  }
  await playAction(page, "Fit");
  const rects = await firstLevelRects(page);
  const camera = await fittedCamera(page, Object.values(rects));
  await expect(zoomLevel(page)).toHaveText(`${Math.round(camera.zoom * 100)}%`);
  // A camera flight takes at most 700 ms.
  await page.waitForTimeout(750);
  const rect = await board.boundingBox();
  const api = rects.api,
    db = rects.db;
  if (!rect || !api || !db) throw new Error("Board bounds are missing.");
  // A point on the trace between the part centers. Phones held upright turn the board.
  const from = { x: api.x + api.w / 2, y: api.y + api.h / 2 },
    to = { x: db.x + db.w / 2, y: db.y + db.h / 2 };
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  const along = 0.46,
    normal = { x: -(to.y - from.y) / length, y: (to.x - from.x) / length };
  const target = {
    x: rect.x + camera.x + (from.x + (to.x - from.x) * along) * camera.zoom + normal.x * offset,
    y: rect.y + camera.y + (from.y + (to.y - from.y) * along) * camera.zoom + normal.y * offset,
  };
  const tile = cacheTile(page);
  await tile.scrollIntoViewIfNeeded();
  const source = await tile.boundingBox();
  if (!source) throw new Error("Cache tile bounds are missing.");
  await page.mouse.move(source.x + source.width / 2, source.y + source.height / 2);
  await page.mouse.down();
  // "Outside" is the top bar: a panel over the board takes no part.
  const bar = await page.locator(".game-top").boundingBox();
  const outsideY = bar ? bar.y + bar.height / 2 : 8;
  await page.mouse.move(target.x, outside ? outsideY : target.y, { steps: 12 });
  // The ghost must not create a stored part before release.
  const mirror = page.getByRole("tree", { name: "Board structure" });
  await expect(mirror.getByRole("treeitem", { name: /^Redis cache,/ })).toHaveCount(0);
  await page.mouse.up();
  return mirror;
}

/** The connections of one part, as the screen reader tree lists them. */
const links = (mirror: ReturnType<Page["getByRole"]>, name: string) =>
  mirror.getByRole("treeitem", { name: new RegExp(`^${name},`) }).getByRole("listitem");

test("a tray drag near the trace inserts the cache and wins with one undo step", async ({
  page,
}) => {
  const mirror = await dragCache(page, { offset: 8 });
  await expect(mirror.getByRole("treeitem", { name: /^Redis cache,/ })).toHaveCount(1);
  // The cache takes the place of the API to database link: three links, none from API to database.
  await expect(mirror).toHaveAttribute("data-connections", "3");
  await expect(links(mirror, "API server")).toHaveText(["http2, Users", /, Redis cache$/]);
  // The live preview passes; Run opens the report.
  const run = page.locator(".play-run");
  await expect(run).toHaveAttribute("data-ready", "true", { timeout: 15_000 });
  await run.click();
  const report = page.locator(".play-report");
  await expect(report).toContainText("Passed", { timeout: 15_000 });
  await report.getByRole("button", { name: "Close report", exact: true }).click();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(mirror.getByRole("treeitem", { name: /^Redis cache,/ })).toHaveCount(0);
  await expect(mirror).toHaveAttribute("data-connections", "2");
  await expect(links(mirror, "API server")).toHaveText(["http2, Users", "sql, Postgres"]);
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await expect(mirror.getByRole("treeitem", { name: /^Redis cache,/ })).toHaveCount(1);
  await expect(run).toHaveAttribute("data-ready", "true", { timeout: 15_000 });
  await run.click();
  await expect(report).toContainText("Passed", { timeout: 15_000 });
  // A scored run on purpose gives the same pass.
  await report.getByRole("button", { name: "Close report", exact: true }).click();
  await page.getByRole("application", { name: "System board", exact: true }).focus();
  await page.keyboard.press("Control+Enter");
  await expect(report).toContainText("Passed", { timeout: 15_000 });
});

test("the guide inserts the cache even when the drop misses the trace", async ({ page }) => {
  const mirror = await dragCache(page, { offset: 32 });
  await expect(mirror).toHaveAttribute("data-connections", "3");
  await expect(links(mirror, "API server")).toHaveText(["http2, Users", /, Redis cache$/]);
});

test("a tray drop away from a trace places a free part and keeps existing connections", async ({
  page,
}) => {
  const mirror = await dragCache(page, { offset: 32, guided: false });
  await expect(mirror.getByRole("treeitem", { name: /^Redis cache,.*0 connections/ })).toHaveCount(
    1,
  );
  await expect(mirror).toHaveAttribute("data-connections", "2");
  await expect(links(mirror, "API server")).toHaveText(["http2, Users", "sql, Postgres"]);
});

test("a tray drop outside the board cancels without adding a part", async ({ page }) => {
  const mirror = await dragCache(page, { outside: true });
  await expect(mirror.getByRole("treeitem", { name: /^Redis cache,/ })).toHaveCount(0);
  await expect(mirror).toHaveAttribute("data-parts", "3");
  await expect(mirror).toHaveAttribute("data-connections", "2");
});
