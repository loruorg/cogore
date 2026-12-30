import { expect, type Locator, type Page } from "@playwright/test";
import { propertyName } from "../../../apps/web/src/lib/property-labels";

/**
 * Run a play screen action by its name: a visible button (top bar, dock or zoom group), else
 * the item of the "More actions" menu (Start over, Watch run, speed, Fit and the panels).
 */
export async function playAction(page: Page, name: string) {
  const play = page.getByRole("region", { name: "Play level", exact: true });
  const direct = play
    .locator(".game-top, .play-dock, .play-zoom")
    .getByRole("button", { name, exact: true });
  if (await direct.isVisible()) {
    await direct.click();
    return;
  }
  await play.getByRole("button", { name: "More actions", exact: true }).click();
  await play.getByRole("menu").getByRole("menuitem", { name, exact: true }).click();
}

/** Open the "Board parts" list from the More actions menu. */
export async function openBoardParts(page: Page) {
  const list = page.getByRole("complementary", { name: "Board parts", exact: true });
  // An open report can cover the board.
  if (await page.locator(".play-report").isVisible()) await closeOpenReport(page);
  if (!(await list.isVisible())) await playAction(page, "Board parts");
  await expect(list).toBeVisible();
  return list;
}

export type BoardItem = { part: string } | { trace: string };
const lastSelected = new WeakMap<Page, BoardItem>();

/**
 * On phones an open report covers the bottom sheet (brief, parts, settings).
 * Close the report, then select the last selected item again: closing a report selects
 * the part that broke first.
 */
export async function showSidePanel(page: Page) {
  const report = page.locator(".play-report");
  if (!(await report.isVisible())) return;
  // Wide screens keep the level panel beside the report. On phones the report covers the
  // settings sheet over the dock.
  const beside = await page.evaluate(
    () => matchMedia("(min-width: 900px), (min-width: 560px) and (max-height: 540px)").matches,
  );
  if (beside) return;
  await closeOpenReport(page);
  const item = lastSelected.get(page);
  if (item) await selectOnBoard(page, item);
}

/** Select a part or a trace by id from the "Board parts" list. Its settings open. */
export async function selectOnBoard(page: Page, target: BoardItem): Promise<Locator> {
  lastSelected.set(page, target);
  const list = await openBoardParts(page);
  if ("part" in target) {
    await list.locator(`[data-part-id="${target.part}"]`).click();
    const inspector = page.locator("section.inspector");
    await expect(inspector).toBeVisible();
    return inspector;
  }
  await list.locator(`[data-link-id="${target.trace}"]`).click();
  const inspector = page.getByRole("region", { name: "Trace settings", exact: true });
  await expect(inspector).toBeVisible();
  return inspector;
}

/** Part and trace ids on the board, from the "Board parts" list. The list closes again. */
export async function boardIds(page: Page) {
  const list = await openBoardParts(page);
  const ids = {
    parts: await list
      .locator("[data-part-id]")
      .evaluateAll((items) => items.map((item) => item.getAttribute("data-part-id") ?? "")),
    traces: await list
      .locator("[data-link-id]")
      .evaluateAll((items) => items.map((item) => item.getAttribute("data-link-id") ?? "")),
  };
  await list.getByRole("button", { name: "Close panel", exact: true }).click();
  await expect(list).toBeHidden();
  return ids;
}

/**
 * The screen point one part step past part b, on the line from part a to part b: a free
 * spot to drop a new part. The test reads the live camera and part positions from the
 * board, so the spot is right on the turned phone board too.
 */
async function spotBeyond(page: Page, a: string, b: string) {
  type Read = { x: number; y: number; zoom: number; clear: boolean } | { error: string };
  let last: Read | undefined;
  for (let attempt = 0; attempt < 40; attempt++) {
    const read: Read = await page.evaluate(
      ([a, b]) => {
        type Node = { x: number; y: number; w: number; h: number };
        type Model = {
          camera: { peek(): { x: number; y: number; zoom: number } };
          scene: { nodes: Map<string, Node> };
        };
        const host = document.querySelector<HTMLElement>(".board-surface");
        if (!host) return { error: "The page has no board." };
        const key = Object.keys(host).find((name) => name.startsWith("__reactFiber$"));
        type Fiber = { memoizedProps?: { model?: Model }; return?: Fiber };
        let fiber = key ? (host as unknown as Record<string, Fiber>)[key] : undefined;
        while (fiber && !fiber.memoizedProps?.model) fiber = fiber.return;
        const model = fiber?.memoizedProps?.model;
        const from = model?.scene.nodes.get(a),
          to = model?.scene.nodes.get(b);
        if (!model || !from || !to) return { error: `No parts ${a} and ${b} on the board.` };
        const center = (node: Node) => ({ x: node.x + node.w / 2, y: node.y + node.h / 2 });
        const world = {
          x: 2 * center(to).x - center(from).x,
          y: 2 * center(to).y - center(from).y,
        };
        const camera = model.camera.peek();
        const box = host.getBoundingClientRect();
        const x = box.x + world.x * camera.zoom + camera.x,
          y = box.y + world.y * camera.zoom + camera.y;
        // The spot needs room for a whole part (144 x 88) that no control covers.
        const clear = [
          [0, 0],
          [-80, -52],
          [80, -52],
          [-80, 52],
          [80, 52],
        ].every(([dx = 0, dy = 0]) => {
          const hit = document.elementFromPoint(x + dx * camera.zoom, y + dy * camera.zoom);
          return Boolean(hit && host.contains(hit));
        });
        return { x, y, zoom: camera.zoom, clear };
      },
      [a, b] as const,
    );
    if (
      !("error" in read) &&
      last &&
      !("error" in last) &&
      Math.abs(last.x - read.x) < 0.5 &&
      Math.abs(last.y - read.y) < 0.5 &&
      last.zoom === read.zoom
    )
      return read;
    last = read;
    await page.waitForTimeout(100);
  }
  throw new Error(
    last && "error" in last ? last.error : "The board camera did not settle in 4 seconds.",
  );
}

/**
 * Drag a tray tile to a free board spot past part b (see spotBeyond), as a player drops a
 * part away from every trace. The board zooms out when the spot is covered or off screen.
 * On phones the tray shows only while nothing is selected.
 */
export async function dragTrayPart(page: Page, name: string, beyond: readonly [string, string]) {
  // Start from the fitted view, so an earlier pan or zoom cannot hide the free spot.
  await playAction(page, "Fit");
  let point = await spotBeyond(page, ...beyond);
  if (!point.clear) {
    // On a portrait board the next shard can be behind the tray even at minimum zoom.
    await page.locator(".board-surface").evaluate((host, target) => {
      const rect = host.getBoundingClientRect();
      host.dispatchEvent(
        new WheelEvent("wheel", {
          deltaX: target.x - rect.left - rect.width / 2,
          deltaY: target.y - rect.top - rect.height / 2,
          bubbles: true,
          cancelable: true,
        }),
      );
    }, point);
    point = await spotBeyond(page, ...beyond);
  }
  for (let step = 0; !point.clear && step < 8; step++) {
    // Touch screens show no zoom buttons. The board takes the minus key.
    await page.getByRole("application", { name: "System board", exact: true }).focus();
    await page.keyboard.press("-");
    point = await spotBeyond(page, ...beyond);
  }
  if (!point.clear) throw new Error(`No free board spot past ${beyond.join(" and ")}.`);
  await expect(page.locator(".tray-part", { hasText: name })).toBeVisible();
  const box = await page.locator(".tray-part", { hasText: name }).boundingBox();
  if (!box) throw new Error(`The tray tile ${name} is not visible.`);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(point.x, point.y, { steps: 12 });
  await page.mouse.up();
}

/**
 * A settings field of the open inspector, by its catalog key. Opens "More settings" if
 * needed. A report that opens on its own on a phone is closed first (see showSidePanel).
 */
export async function settingField(
  page: Page,
  key: string,
  role: "spinbutton" | "checkbox" | "combobox" = "spinbutton",
) {
  const inspector = page.locator("section.inspector");
  const field = inspector.getByRole(role, { name: propertyName(key), exact: true });
  const more = inspector.locator("details.inspector-more");
  await expect(async () => {
    await showSidePanel(page);
    if (
      !(await field.isVisible()) &&
      (await more.isVisible()) &&
      !(await more.evaluate((element) => (element as HTMLDetailsElement).open))
    )
      await more.locator("summary").click({ timeout: 2000 });
    await expect(field).toBeVisible({ timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  return field;
}

/** A control of the open trace settings by its visible name, such as "Protocol". */
export async function traceControl(
  page: Page,
  role: "spinbutton" | "checkbox" | "combobox",
  name: string,
) {
  const control = page
    .getByRole("region", { name: "Trace settings", exact: true })
    .getByRole(role, { name, exact: true });
  await expect(async () => {
    await showSidePanel(page);
    await expect(control).toBeVisible({ timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  return control;
}

/**
 * Type a number into an inspector field and commit it with Tab. A passing live check can
 * open the report at once, which hides the side panel on phones, so the stored value is
 * read from the field also when it is hidden.
 */
export async function setSetting(page: Page, key: string, value: number | string) {
  await expect(async () => {
    const field = await settingField(page, key);
    await field.fill(String(value), { timeout: 2000 });
    await field.press("Tab", { timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  await expect(
    page
      .locator("section.inspector")
      .getByRole("spinbutton", { name: propertyName(key), exact: true, includeHidden: true }),
  ).toHaveValue(String(value));
}

/** Close the settings of the selected item, so nothing is selected. */
export async function closeSettings(page: Page) {
  lastSelected.delete(page);
  const close = page.getByRole("button", { name: "Close settings", exact: true });
  await expect(async () => {
    await showSidePanel(page);
    if (await close.isVisible()) await close.click({ timeout: 2000 });
    await expect(page.locator("section.inspector")).toHaveCount(0, { timeout: 1000 });
  }).toPass({ timeout: 30_000 });
}

/** The report verdicts: board levels say Passed or Failed, answer levels Correct or Not yet. */
export const verdict = (pass: boolean) => (pass ? /^(Passed|Correct)$/ : /^(Failed|Not yet)$/);

/** Wait until no scored test or live check runs. */
export async function playIdle(page: Page) {
  const play = page.getByRole("region", { name: "Play level", exact: true });
  await expect(play).not.toHaveAttribute("data-busy", "true", { timeout: 30_000 });
  await expect(play.locator(".goals[data-testing]")).toHaveCount(0, { timeout: 30_000 });
}

/** Let the panel finish its slide before a pointer press stops its animation. */
export async function waitForReportMotion(report: Locator) {
  await report.evaluate(async (panel) => {
    await Promise.allSettled(panel.getAnimations().map((motion) => motion.finished));
  });
}

export async function closeReport(page: Page) {
  const report = page.locator(".play-report");
  await waitForReportMotion(report);
  await report.getByRole("button", { name: "Close report", exact: true }).click();
  await expect(report).toHaveCount(0);
}

/** Close an open report and wait until the play page is idle with no report. */
export async function closeOpenReport(page: Page) {
  const report = page.locator(".play-report");
  await playIdle(page);
  if (!(await report.isVisible())) return;
  await closeReport(page);
  await playIdle(page);
}

/**
 * Make a scored run: the Run or Check answer button when the level has it, else Control+Enter
 * on the board.
 */
export async function scoredRun(page: Page, pass: boolean) {
  const play = page.getByRole("region", { name: "Play level", exact: true });
  const report = page.locator(".play-report");
  await closeOpenReport(page);
  const run = play.locator(".play-run");
  if (await run.count()) {
    await expect(run).toBeEnabled();
    await run.click();
  } else {
    await play.getByRole("application", { name: "System board", exact: true }).focus();
    await page.keyboard.press("Control+Enter");
  }
  await expect(report.locator(".report-verdict")).toHaveText(verdict(pass), { timeout: 30_000 });
  if (await run.count()) await expect(run).toBeEnabled();
  return report;
}

/** Failures earn no stars. Only a pass shows a row of stars. */
export async function expectReportStars(report: Locator, stars: number) {
  await expect(report).toHaveAttribute("data-stars", String(stars));
  if (stars === 0) {
    await expect(report).toHaveAttribute("data-pass", "false");
    await expect(report.locator(".report-pads")).toHaveCount(0);
  } else {
    await expect(reportStars(report, stars)).toBeVisible();
    await expect(report.locator('.report-pads [data-on="true"]')).toHaveCount(stars);
  }
}

/** The star count the report shows. */
export const reportStars = (report: Locator, stars: number) =>
  report.getByRole("img", { name: `${stars} of 3 stars`, exact: true });
