import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { pathCoreFixture } from "./support/path-core";

const ids = ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] as const;
const path = JSON.parse(
  readFileSync(new URL("../../packages/content/core/path.json", import.meta.url), "utf8"),
) as { chapters: Array<{ levels: string[]; opensWorlds: string[] }> };
/** The one anchored row of a level on the levels page. */
const row = (page: Page, id: string) => page.locator(`.map-row[data-level="${id}"]`);

/** Wait until the map island runs, so a tap opens the popover and not the link. */
async function mapReady(page: Page) {
  await page.locator("astro-island:not([ssr]) .map").waitFor();
}

/** Store passes on this device, as a finished level does, and tell the map. */
async function seedPasses(page: Page, levels: readonly string[]) {
  await page.evaluate(async (levels) => {
    // The page creates the store on its first visit. Wait for it.
    for (let tries = 0; ; tries++) {
      const db = await new Promise<IDBDatabase>((resolve, reject) => {
        const open = indexedDB.open("cogore-local");
        open.onerror = () => reject(open.error);
        open.onsuccess = () => resolve(open.result);
      });
      if (!db.objectStoreNames.contains("progress")) {
        db.close();
        if (tries > 50) throw new Error("The local progress store is missing.");
        await new Promise((resolve) => setTimeout(resolve, 100));
        continue;
      }
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction("progress", "readwrite");
        const now = new Date().toISOString();
        for (const levelRef of levels)
          tx.objectStore("progress").put({
            levelRef,
            attempts: 1,
            bestCost: 18,
            bestP99: 84,
            bestParts: 3,
            bestReport: {},
            firstPassAt: now,
            stars: 2,
            updatedAt: now,
          });
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
      });
      db.close();
      document.dispatchEvent(new CustomEvent("cogore:progress"));
      return;
    }
  }, levels);
}

test("the map opens all five checked Path levels through the level popover", async ({ page }) => {
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/map");
  // Levels open one by one as the player passes them. The player can open them all.
  await page.getByRole("button", { name: "Open all levels", exact: true }).click();
  for (const id of ids) {
    // A link to /map#<id> opens the chapter or world of that level.
    await page.goto(`/map#${id}`);
    await mapReady(page);
    await expect(page.getByRole("searchbox", { name: "Find a level" })).toBeEnabled();
    const link = row(page, id).locator(`a.map-row-body[href="/play/${id}"]`);
    await expect(link).toBeVisible();
    await expect(link).toContainText(pathCoreFixture(id, true).title);
    // A tap on a pad opens a small popover with the level facts and Play.
    await link.click();
    const popover = page.getByRole("dialog", { name: pathCoreFixture(id, true).title });
    const play = popover.getByRole("link", { name: "Play", exact: true });
    await expect(play).toBeFocused();
    await play.click();
    await expect(page).toHaveURL(new RegExp(`/play/${id}$`));
    await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible();
    await expect(
      page.getByRole("button", {
        name: id === "light-07" ? "Run" : "Check answer",
        exact: true,
      }),
    ).toBeVisible();
  }
  expect(errors).toEqual([]);
});

test("the map lists all five Path levels in both themes with JavaScript off", async ({
  browser,
  page,
  baseURL,
}) => {
  if (!baseURL) throw new Error("The Path map needs its fixed local site origin.");
  for (const colorScheme of ["dark", "light"] as const) {
    const context = await browser.newContext({
      baseURL,
      colorScheme,
      javaScriptEnabled: false,
      viewport: page.viewportSize(),
    });
    try {
      const staticPage = await context.newPage();
      await staticPage.goto("/map");
      // The trace and every chapter are in the server HTML.
      await expect(staticPage.locator(".map-chapter")).toHaveCount(path.chapters.length);
      await expect(staticPage.locator(".map-chapter > .map-trace")).toHaveCount(
        path.chapters.length,
      );
      for (const id of ids) {
        await expect(row(staticPage, id)).toHaveCount(1);
        // Closed chapters and worlds open with a plain click, with no script.
        const fold = staticPage.locator("details").filter({ has: row(staticPage, id) });
        if (!(await fold.evaluate((element) => (element as HTMLDetailsElement).open)))
          await fold.locator("summary").click();
        await expect(row(staticPage, id)).toBeVisible();
        await expect(row(staticPage, id)).toContainText(pathCoreFixture(id, true).title);
      }
      // Progress lives in the browser, so without a script the rows past the first level
      // show as locked. Each level page still opens at its own address.
      await staticPage.goto("/play/light-07");
      await expect(
        staticPage.getByRole("heading", {
          name: pathCoreFixture("light-07", true).title,
          exact: true,
        }),
      ).toBeVisible();
    } finally {
      await context.close();
    }
  }
});

test("a new player sees the core path and only the worlds its chapters opened", async ({
  page,
}) => {
  await page.goto("/map");
  await mapReady(page);
  const first = path.chapters[0];
  const second = path.chapters[1];
  if (!first || !second) throw new Error("The core path needs two chapters.");
  await expect(page.locator(".map-chapter")).toHaveCount(path.chapters.length);
  // One current level, on the first chapter; its worlds are open, later worlds are not.
  await expect(page.locator('.map-row[data-state="next"]')).toHaveCount(1);
  await expect(row(page, first.levels[0] ?? "")).toHaveAttribute("data-state", "next");
  for (const world of path.chapters.slice(1).flatMap((chapter) => chapter.opensWorlds))
    await expect(page.locator(`.map-world[id="${world}"]`)).toBeHidden();
  const opened = page.locator(".map-world:not([hidden])");
  for (const world of await opened.evaluateAll((items) => items.map((item) => item.id)))
    expect(first.opensWorlds).toContain(world);
  // Passing the first chapter reaches the second one, which opens its worlds.
  await seedPasses(page, first.levels);
  await expect(row(page, second.levels[0] ?? "")).toHaveAttribute("data-state", "next");
  await expect(row(page, first.levels[0] ?? "")).toHaveAttribute("data-state", "passed");
  for (const world of second.opensWorlds) {
    const zone = page.locator(`.map-world[id="${world}"]`);
    if (await zone.count()) await expect(zone).toBeVisible();
  }
  for (const world of path.chapters.slice(2).flatMap((chapter) => chapter.opensWorlds))
    await expect(page.locator(`.map-world[id="${world}"]`)).toBeHidden();
  // The popover of a passed level shows its best result. Its chapter is folded now.
  await page.locator(".map-chapter").first().locator(":scope > .map-fold > summary").click();
  await row(page, first.levels[0] ?? "")
    .locator("a.map-row-body")
    .click();
  const popover = page.getByRole("dialog");
  await expect(popover).toContainText("18 USD/mo");
  await expect(popover.getByRole("img", { name: "2 of 3 stars" })).toBeVisible();
});

test("a pad opens its popover with the keyboard and Esc returns to the pad", async ({ page }) => {
  await page.goto("/map");
  await mapReady(page);
  const first = path.chapters[0]?.levels[0] ?? "";
  const pad = row(page, first).locator("a.map-row-body");
  // The accessible name starts with the visible number and title.
  await expect(pad).toHaveAccessibleName(/^01 \S/);
  await pad.focus();
  await page.keyboard.press("Enter");
  const popover = page.getByRole("dialog");
  await expect(popover).toBeVisible();
  await expect(popover.getByRole("link", { name: "Play", exact: true })).toBeFocused();
  // The level page is a text link; Play stays the one filled button.
  await expect(popover.getByRole("link", { name: "Level page", exact: true })).toHaveAttribute(
    "href",
    `/l/${first}`,
  );
  await expect(popover.locator(".btn-primary")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(popover).toBeHidden();
  await expect(pad).toBeFocused();
  // A second Enter on the pad, then Enter on Play, opens the level.
  await page.keyboard.press("Enter");
  await expect(popover.getByRole("link", { name: "Play", exact: true })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(new RegExp(`/play/${first}$`));
});

test("the read mark runs to the current pad and stops with reduced motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/map");
  const mark = page.locator(".map-mark");
  await expect(mark).toHaveCount(1);
  await expect(mark).toBeVisible();
  // Labels of each row share one top line.
  const tops = await page
    .locator(".map-fold[open] .map-row-body")
    .evaluateAll((rows) =>
      rows.map((body) =>
        [".map-row-number", ".map-row-title"].map(
          (name) => body.querySelector(name)?.getBoundingClientRect().top ?? Number.NaN,
        ),
      ),
    );
  expect(tops.length).toBeGreaterThan(1);
  for (const [number = 0, title = 0] of tops)
    expect(Math.abs(number - title)).toBeLessThanOrEqual(1);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(mark).toBeHidden();
  // The current pad stays filled, so the place is clear without motion.
  const fill = await page
    .locator('.map-row[data-state="next"] .map-pad-body')
    .evaluate((element) => getComputedStyle(element).fill);
  expect(fill).not.toBe("none");
});

test("the map links to today's Daily with its number and time left", async ({
  browser,
  page,
  baseURL,
}) => {
  await page.goto("/map");
  const daily = page.locator("main a.map-daily");
  test.skip((await daily.count()) === 0, "This build has no Daily page.");
  await expect(daily).toHaveAttribute("href", "/daily");
  await expect(daily).toHaveText(/^Daily, [A-Z][a-z]+ \d+ · \d\d:\d\d left$/);
  const number = Math.floor((Date.now() - Date.UTC(2026, 0, 1)) / 86_400_000) + 1;
  await expect(daily).toContainText(`#${number} `);
  if (!baseURL) throw new Error("The map needs its fixed local site origin.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  try {
    const staticPage = await context.newPage();
    await staticPage.goto("/map");
    await expect(staticPage.locator("main a.map-daily")).toHaveText("Daily");
  } finally {
    await context.close();
  }
});

test("map controls are at least 44 px and the page never scrolls sideways", async ({ page }) => {
  await page.goto("/map");
  await page.locator(".map-row[data-state=next] a.map-row-body").waitFor();
  const small = await page.locator("main").evaluate((main) =>
    [...main.querySelectorAll<HTMLElement>("a[href], button, input, summary")]
      .filter((element) => {
        const box = element.getBoundingClientRect();
        return (
          box.width > 0 &&
          box.height > 0 &&
          !element.closest("[hidden], details:not([open]) > :not(summary)")
        );
      })
      .map((element) => {
        const box = element.getBoundingClientRect();
        return {
          text: element.textContent?.trim().slice(0, 30),
          width: box.width,
          height: box.height,
        };
      })
      .filter((box) => box.width < 44 || box.height < 44),
  );
  expect(small).toEqual([]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
