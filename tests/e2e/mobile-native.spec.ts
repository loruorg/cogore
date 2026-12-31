import { type BrowserContext, devices, expect, type Page, test } from "@playwright/test";
import { cacheTile, openFirstLevel } from "./support/first-level";

// Mobile-native rules (user request 2026-10-12): the web app must feel installed on a
// phone. Each phone runs in its own engine: iPhone 13 in WebKit, Pixel 7 in Chromium.
// Desktop projects skip this file. Emulation cannot show sticky hover, the tap delay,
// rubber-banding or input zoom, so those rules are checked in the loaded CSS.
const { defaultBrowserType: _iphoneEngine, ...iphone13 } = devices["iPhone 13"];
const { defaultBrowserType: _pixelEngine, ...pixel7 } = devices["Pixel 7"];
const phones = [
  { name: "iPhone 13", engine: "webkit", device: iphone13 },
  { name: "Pixel 7", engine: "chromium", device: pixel7 },
] as const;
const themes = [
  { id: "oxblood", name: "Night", scheme: "dark", top: "#050505" },
  { id: "white-mask", name: "Day", scheme: "light", top: "#fafafa" },
] as const;
const pages = [
  { path: "/", app: false },
  { path: "/map", app: false },
  { path: "/play/signal-01", app: true },
  { path: "/sandbox", app: true },
  { path: "/settings", app: false },
] as const;
const slug = (path: string) => path.replace(/\W+/g, "-").replace(/^-|-$/g, "") || "home";

async function open(page: Page, path: string) {
  if (path.startsWith("/play/")) await openFirstLevel(page, path);
  else await page.goto(path);
  if (path === "/sandbox")
    await expect(page.locator(".board-surface canvas")).toBeVisible({ timeout: 30_000 });
  await page.evaluate(() => document.fonts.ready);
}

/** Rules in the loaded style sheets that break the mobile rules. */
async function cssProblems(page: Page) {
  return page.evaluate(() => {
    const hover: string[] = [];
    const viewportHeight: string[] = [];
    const visit = (rules: CSSRuleList, where: string) => {
      for (const rule of Array.from(rules)) {
        if (rule instanceof CSSStyleRule) {
          if (rule.selectorText.includes(":hover")) {
            let gated = false;
            for (let parent = rule.parentRule; parent; parent = parent.parentRule)
              if (
                parent instanceof CSSMediaRule &&
                /hover:\s*hover/.test(parent.conditionText) &&
                /pointer:\s*fine/.test(parent.conditionText)
              )
                gated = true;
            if (!gated) hover.push(`${where}: ${rule.selectorText}`);
          }
          if (/(^|[^\w.])100vh\b/.test(rule.style.cssText))
            viewportHeight.push(`${where}: ${rule.selectorText}`);
        }
        if ("cssRules" in rule && rule.cssRules) visit(rule.cssRules as CSSRuleList, where);
      }
    };
    for (const sheet of Array.from(document.styleSheets)) {
      try {
        visit(sheet.cssRules, sheet.href ?? "inline");
      } catch {
        // A cross-origin sheet has no readable rules. The site loads none.
      }
    }
    return { hover, viewportHeight };
  });
}

/** Fields under 16 px make iOS zoom the page on focus. */
async function smallFields(page: Page) {
  return page.evaluate(() =>
    Array.from(
      document.querySelectorAll<HTMLElement>(
        'input:not([type="checkbox"], [type="radio"], [type="range"], [type="hidden"], [type="file"]), select, textarea',
      ),
    )
      .filter((field) => field.getClientRects().length > 0)
      .map((field) => ({
        field: field.outerHTML.slice(0, 80),
        size: Number.parseFloat(getComputedStyle(field).fontSize),
      }))
      .filter(({ size }) => size < 16),
  );
}

const themeColors = (page: Page) =>
  page.evaluate(() =>
    Array.from(document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')).map((meta) =>
      meta.content.toLowerCase(),
    ),
  );

/** Chromium can emulate the notch and the home bar; WebKit cannot. */
async function safeArea(
  context: BrowserContext,
  page: Page,
  insets: { top: number; right: number; bottom: number; left: number },
) {
  const cdp = await context.newCDPSession(page);
  await cdp.send("Emulation.setSafeAreaInsetsOverride", { insets });
}

/** How far the content of an element sits from each viewport edge. A bar can clear the
 *  notch with its padding or with its position, so both count. */
const box = (page: Page, selector: string) =>
  page
    .locator(selector)
    .first()
    .evaluate((element) => {
      const style = getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return {
        top: rect.top + Number.parseFloat(style.paddingTop),
        right: innerWidth - rect.right + Number.parseFloat(style.paddingRight),
        bottom: innerHeight - rect.bottom + Number.parseFloat(style.paddingBottom),
        left: rect.left + Number.parseFloat(style.paddingLeft),
        rect: { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom },
      };
    });

for (const phone of phones)
  test.describe(phone.name, () => {
    test.beforeEach(({ browserName }, info) => {
      test.skip(
        browserName !== phone.engine || !info.project.name.startsWith("mobile"),
        `${phone.name} runs in ${phone.engine} on a mobile project.`,
      );
    });
    test.use(phone.device);

    for (const theme of themes)
      test.describe(theme.id, () => {
        test.use({ colorScheme: theme.scheme });

        test("pages fit the phone and follow the mobile rules", async ({ page }, info) => {
          for (const { path, app } of pages) {
            await open(page, path);
            await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
            expect(
              await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
              `${path} scrolls sideways`,
            ).toBe(true);
            await expect.poll(() => themeColors(page)).toEqual([theme.top, theme.top]);
            const root = await page.evaluate(() => {
              const style = getComputedStyle(document.documentElement);
              return {
                tap: style.getPropertyValue("-webkit-tap-highlight-color"),
                overscroll: style.overscrollBehaviorY,
              };
            });
            expect(root.tap).toBe("rgba(0, 0, 0, 0)");
            // App pages hold the page still; read pages keep pull to refresh.
            expect(root.overscroll, path).toBe(app ? "none" : "auto");
            expect(await smallFields(page), `${path} has fields under 16 px`).toEqual([]);
            const css = await cssProblems(page);
            expect(css.hover, `${path} has hover rules without a fine pointer gate`).toEqual([]);
            expect(css.viewportHeight, `${path} uses 100vh`).toEqual([]);
            const control = await page
              .locator("button:visible, .btn:visible")
              .first()
              .evaluate((button) => {
                const style = getComputedStyle(button);
                return {
                  touch: style.touchAction,
                  select: style.userSelect || style.getPropertyValue("-webkit-user-select"),
                };
              });
            expect(control.touch).toMatch(/manipulation|pan-|none/);
            expect(control.select).toBe("none");
            await page.screenshot({
              path: info.outputPath(`${slug(phone.name)}-${theme.id}-${slug(path)}.png`),
            });
          }
          // Body text stays selectable: only controls drop selection.
          const text = await page
            .locator("main p")
            .first()
            .evaluate((p) => getComputedStyle(p).userSelect || "auto");
          expect(text).not.toBe("none");
        });

        test("a tap on a tray part places it and a swipe along the tray scrolls it", async ({
          page,
        }) => {
          await openFirstLevel(page);
          const tile = cacheTile(page);
          // The tray is one row on a phone: the browser keeps the sideways swipe.
          expect(await tile.evaluate((element) => getComputedStyle(element).touchAction)).toBe(
            "pan-x",
          );
          expect(
            await page
              .locator(".tray-parts")
              .evaluate((element) => getComputedStyle(element).scrollSnapType),
          ).toContain("x");
          await tile.tap();
          const run = page.locator(".play-run");
          await expect(run).toHaveAttribute("data-ready", "true", { timeout: 15_000 });
          await run.tap();
          const report = page.locator(".play-report");
          await expect(report).toBeVisible({ timeout: 15_000 });
          await expect(report).toContainText("Passed");
          expect(
            await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
          ).toBe(true);
        });

        test("sheets dock to the bottom, hold the page, and close", async ({ page }) => {
          await page.goto("/map");
          const viewport = page.viewportSize();
          if (!viewport) throw new Error("The phone has no viewport.");
          await page.getByRole("button", { name: "Menu", exact: true }).tap();
          const menu = page.getByRole("dialog", { name: "Menu", exact: true });
          await expect(menu).toBeVisible();
          // The sheet rises with a spring, so its rest position comes after it shows.
          await expect
            .poll(async () => {
              const bounds = await menu.boundingBox();
              return bounds && Math.abs(bounds.y + bounds.height - viewport.height);
            })
            .toBeLessThanOrEqual(1);
          expect(
            await page.evaluate(() => {
              const style = getComputedStyle(document.documentElement);
              return [style.overflowY, style.overscrollBehaviorY];
            }),
          ).toEqual(["hidden", "none"]);
          await menu.getByRole("button", { name: "Close", exact: true }).tap();
          await expect(menu).toBeHidden();

          await openFirstLevel(page);
          await page.getByRole("button", { name: "Details", exact: true }).tap();
          const brief = page.getByRole("dialog");
          await expect(brief).toBeVisible();
          await brief.getByRole("button", { name: "Close", exact: true }).tap();
          await expect(brief).toBeHidden();
        });

        test("the sign-in email field types with the right keyboard and no zoom", async ({
          page,
        }) => {
          await page.goto("/settings");
          await page.getByRole("button", { name: "Sign in", exact: true }).first().tap();
          const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
          await expect(sheet).toBeVisible();
          const email = sheet.getByRole("textbox", { name: "Email", exact: true });
          await email.tap();
          await email.pressSequentially("Player@Example.com");
          await expect(email).toHaveValue("Player@Example.com");
          const field = await email.evaluate((input: HTMLInputElement) => ({
            type: input.type,
            size: Number.parseFloat(getComputedStyle(input).fontSize),
            capitalize: input.getAttribute("autocapitalize"),
            correct: input.getAttribute("autocorrect"),
            enter: input.getAttribute("enterkeyhint"),
            complete: input.autocomplete,
            scale: visualViewport?.scale ?? 1,
          }));
          expect(field).toEqual({
            type: "email",
            size: 16,
            capitalize: "none",
            correct: "off",
            enter: "send",
            complete: "email",
            scale: 1,
          });
          expect(await smallFields(page)).toEqual([]);
        });

        test("a theme picked in Settings sets the status bar color", async ({ page }) => {
          const other = themes.find((item) => item.id !== theme.id);
          if (!other) throw new Error("Two house themes are expected.");
          await page.goto("/settings");
          await page.getByRole("button", { name: other.name, exact: true }).tap();
          await expect(page.locator("html")).toHaveAttribute("data-theme", other.id);
          await expect.poll(() => themeColors(page)).toEqual([other.top, other.top]);
          // The saved choice applies before the first paint on the next page.
          await page.goto("/map", { waitUntil: "domcontentloaded" });
          expect(await themeColors(page)).toEqual([other.top, other.top]);
          await page.goto("/settings");
          await page.getByRole("button", { name: "Use device appearance", exact: true }).tap();
          await expect.poll(() => themeColors(page)).toEqual([theme.top, theme.top]);
        });
      });

    test("a finger swipe along the tray scrolls it and a drag up places the part", async ({
      page,
      context,
      browserName,
    }) => {
      test.skip(browserName !== "chromium", "Only Chromium takes raw touch input here.");
      // Level 1 offers one part, so its tray never scrolls. This level offers seven.
      await page.goto("/play/light-12");
      await expect(page.locator(".board-surface canvas")).toBeVisible({ timeout: 30_000 });
      const brokerTile = page.locator(".tray-part", { hasText: "Message broker" });
      await expect(brokerTile).toBeEnabled({ timeout: 30_000 });
      const cdp = await context.newCDPSession(page);
      const touch = async (points: { x: number; y: number }[]) => {
        const [first, ...rest] = points;
        if (!first) return;
        await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [first] });
        for (const point of rest)
          await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [point] });
        await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      };
      const path = (from: { x: number; y: number }, to: { x: number; y: number }) =>
        Array.from({ length: 13 }, (_, step) => ({
          x: from.x + ((to.x - from.x) * step) / 12,
          y: from.y + ((to.y - from.y) * step) / 12,
        }));
      const mirror = page.getByRole("tree", { name: "Board structure" });
      const placed = mirror.getByRole("treeitem", { name: /^Message broker,/ });
      await expect(placed).toHaveCount(0);
      const tile = await brokerTile.boundingBox();
      const board = await page
        .getByRole("application", { name: "System board", exact: true })
        .boundingBox();
      if (!tile || !board) throw new Error("The tray or the board has no box.");
      const start = { x: tile.x + tile.width * 0.6, y: tile.y + tile.height / 2 };
      // Sideways: the tray scrolls and no part leaves it.
      await touch(path(start, { x: start.x - 160, y: start.y }));
      await expect
        .poll(() => page.locator(".tray-parts").evaluate((tray) => tray.scrollLeft))
        .toBeGreaterThan(0);
      await expect(placed).toHaveCount(0);
      // The swipe can leave a fling that runs after one reset, so reset until it rests.
      await expect
        .poll(() =>
          page.locator(".tray-parts").evaluate((tray) => {
            tray.scrollTo({ left: 0, behavior: "instant" });
            return tray.scrollLeft;
          }),
        )
        .toBe(0);
      // Up onto the board: the drag places the part.
      // An empty board area, clear of the goal card and the parts.
      await touch(path(start, { x: board.x + board.width * 0.2, y: board.y + board.height * 0.6 }));
      await expect(placed).toHaveCount(1);
    });

    test("controls answer on press", async ({ page }) => {
      await page.goto("/map");
      const menu = page.getByRole("button", { name: "Menu", exact: true });
      const center = await menu.boundingBox();
      if (!center) throw new Error("The menu button has no box.");
      await page.mouse.move(center.x + center.width / 2, center.y + center.height / 2);
      const fill = () => menu.evaluate((button) => getComputedStyle(button).backgroundColor);
      const rest = await fill();
      await page.mouse.down();
      await expect.poll(fill).not.toBe(rest);
      await page.mouse.up();
      await expect(page.getByRole("dialog", { name: "Menu", exact: true })).toBeVisible();
    });

    test("fixed bars, sheets and toasts clear the notch and the home bar", async ({
      page,
      context,
      browserName,
    }) => {
      test.skip(browserName !== "chromium", "Only Chromium can emulate safe-area insets.");
      const portrait = { top: 47, right: 0, bottom: 34, left: 0 };
      await safeArea(context, page, portrait);
      await page.goto("/");
      expect((await box(page, ".site-header")).top).toBeGreaterThanOrEqual(portrait.top);
      await page.goto("/map");
      expect((await box(page, ".site-header")).top).toBeGreaterThanOrEqual(portrait.top);
      await page.getByRole("button", { name: "Menu", exact: true }).tap();
      // The sheet rises with a spring; measure it at rest.
      await expect
        .poll(async () => (await box(page, "#site-menu")).bottom)
        .toBeGreaterThanOrEqual(portrait.bottom);
      await page.keyboard.press("Escape");
      await openFirstLevel(page);
      expect((await box(page, ".game-top")).top).toBeGreaterThanOrEqual(portrait.top);
      expect((await box(page, ".play-dock")).bottom).toBeGreaterThanOrEqual(portrait.bottom);
      await cacheTile(page).tap();
      await expect(page.locator(".play-run")).toHaveAttribute("data-ready", "true", {
        timeout: 15_000,
      });
      await page.locator(".play-run").tap();
      await expect(page.locator(".play-report")).toBeVisible({ timeout: 15_000 });
      await expect
        .poll(async () => (await box(page, ".report-actions")).bottom)
        .toBeGreaterThanOrEqual(portrait.bottom);
      await page.goto("/sandbox");
      expect((await box(page, ".sandbox-bar")).bottom).toBeGreaterThanOrEqual(portrait.bottom);

      // Held sideways: the notch is at one side and the home bar is lower.
      const viewport = page.viewportSize();
      if (!viewport) throw new Error("The phone has no viewport.");
      await page.setViewportSize({ width: viewport.height, height: viewport.width });
      const landscape = { top: 0, right: 47, bottom: 21, left: 47 };
      await safeArea(context, page, landscape);
      await openFirstLevel(page);
      const top = await box(page, ".game-top");
      expect(top.left).toBeGreaterThanOrEqual(landscape.left);
      expect(top.right).toBeGreaterThanOrEqual(landscape.right);
      expect((await box(page, ".hud-start")).left).toBeGreaterThanOrEqual(landscape.left);
      const bar = await box(page, ".play-dock");
      expect(bar.right).toBeGreaterThanOrEqual(landscape.right);
      expect(bar.bottom).toBeGreaterThanOrEqual(landscape.bottom);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      );
      // Board tools that float at the right edge stay clear of the notch.
      await page.goto("/sandbox");
      await expect(page.locator(".board-surface canvas")).toBeVisible({ timeout: 30_000 });
      for (const selector of [".board-zoom", ".board-game-tools"]) {
        const tool = await box(page, selector);
        expect(viewport.height - tool.rect.right, selector).toBeGreaterThanOrEqual(landscape.right);
      }
      expect((await box(page, ".sandbox-bar")).bottom).toBeGreaterThanOrEqual(landscape.bottom);
      await page.goto("/map");
      const header = await box(page, ".site-header");
      expect(header.left).toBeGreaterThanOrEqual(landscape.left);
      expect(header.right).toBeGreaterThanOrEqual(landscape.right);
    });
  });
