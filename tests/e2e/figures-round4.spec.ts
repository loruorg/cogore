import { expect, type Locator, test } from "@playwright/test";

// Isometric figures, round 4: own data sets on sub-concept pages, the stage strip of staged
// runs, challenge thumbnails, and figures on level, comparison, duel, rank and 404 pages.

/** Sub-concept pages with their own figure state: [page, kind]. */
const subs: [sub: string, kind: string][] = [
  ["cache-key-normalization", "hitpath"],
  ["negative-caching", "hitpath"],
  ["scan-resistant-eviction", "hitpath"],
  ["semantic-cache", "hitpath"],
  ["when-a-cache-does-not-help", "hitpath"],
  ["shared-and-private-split", "hitpath"],
  ["edge-offload", "hitpath"],
  ["prefix-cache", "hitpath"],
  ["request-coalescing", "hitpath"],
  ["shard-key-choice", "spread"],
  ["hot-key-copies", "spread"],
  ["least-connections", "spread"],
  ["cell-architecture", "spread"],
  ["sharded-counter", "spread"],
  ["coin-or-account-model", "spread"],
  ["parallel-fan-out", "hops"],
  ["n-plus-one-queries", "hops"],
  ["service-boundary-cost", "hops"],
  ["connection-reuse", "hops"],
  ["zero-rtt-early-data", "hops"],
  ["health-check-failover", "detect"],
  ["warm-standby-region", "detect"],
  ["anycast-failover", "detect"],
  ["serve-stale", "detect"],
  ["graceful-degradation", "detect"],
  ["backlog-drain-rate", "drain"],
  ["bounded-queue", "drain"],
  ["dead-letter-queue", "drain"],
  ["visibility-timeout", "drain"],
  ["connection-pooling", "pool"],
  ["bulkheads", "pool"],
  ["sandboxed-code-execution", "pool"],
];

/** One input per kind and the readout after it (reduced motion: the state shows at once). */
const inputs: [sub: string, keys: string[], readout: RegExp][] = [
  ["cache-key-normalization", ["Space"], /Raw URLs as keys · hit ratio 3% · 97 of 100/],
  ["least-connections", ["Space"], /Round robin · slow backend 150 requests\/s · its CPU 375%/],
  ["shard-key-choice", ["ArrowLeft"], /Date key · busiest shard 18,000 writes\/s/],
  ["parallel-fan-out", ["Space"], /One after another · .*= 185 ms/],
  ["zero-rtt-early-data", ["Space"], /Full handshake · round trips of 90 ms: 2 · 180 ms/],
];

async function live(card: Locator) {
  await card.scrollIntoViewIfNeeded();
  await expect(card).toHaveAttribute("data-fx-live", "", { timeout: 15_000 });
}

function readable(text: string | null) {
  expect((text ?? "").length).toBeGreaterThan(6);
  expect(text ?? "").not.toMatch(/[{}]|NaN|undefined|figures\./);
}

test.describe("round 4 sub-concept figures", () => {
  test("each sub-concept page shows its own data set, complete with JavaScript off", async ({
    browser,
  }) => {
    test.setTimeout(180_000);
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    let shown = 0;
    for (const [sub, kind] of subs) {
      // A content pack can leave a page out; every page that ships must show its set.
      const response = await page.goto(`/learn/${sub}`);
      if (response?.status() === 404) continue;
      shown += 1;
      const card = page.locator(`.learn-figure [data-figure="${kind}"]`);
      await expect(card, sub).toHaveCount(1);
      await expect(card.locator("svg.fx-svg"), sub).toHaveAttribute("data-set", sub);
      readable(await card.locator("[data-fx-readout]").textContent());
      await expect(card.locator(".fx-stage")).not.toHaveAttribute("role", /.+/);
    }
    expect(shown).toBeGreaterThanOrEqual(20);
    await context.close();
  });

  test("the data sets answer their controls", async ({ page }) => {
    test.setTimeout(120_000);
    await page.emulateMedia({ reducedMotion: "reduce" });
    for (const [sub, keys, readout] of inputs) {
      await page.goto(`/learn/${sub}`);
      const card = page.locator(".learn-figure [data-figure]");
      await live(card);
      const stage = card.locator(".fx-stage");
      const box = await stage.boundingBox();
      expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
      await stage.focus();
      for (const key of keys) await page.keyboard.press(key);
      await expect(card.locator("[data-fx-readout]"), sub).toHaveText(readout);
    }
  });
});

test.describe("round 4 page figures", () => {
  test("a comparison page shows the two sides as one figure in two modes", async ({ page }) => {
    await page.goto("/vs/lru-vs-lfu");
    const cards = page.locator(".vs-figures [data-figure='hitpath']");
    await expect(cards).toHaveCount(2);
    await expect(cards.nth(0).locator("svg")).toHaveAttribute("data-mode", "0");
    await expect(cards.nth(1).locator("svg")).toHaveAttribute("data-mode", "1");
    await expect(cards.nth(0).locator(".fx-title")).toHaveText("LRU");
    await expect(cards.nth(1).locator("[data-fx-readout]")).toHaveText(/LFU during the scan/);
    await page.goto("/vs/b-tree-vs-lsm-tree");
    await expect(page.locator(".vs-figures [data-figure]")).toHaveCount(2);
  });

  test("a level page shows a figure; answer levels show no readout", async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await page.goto("/l/cache-02");
    const tune = page.locator(".level-figure [data-figure='caching']");
    await expect(tune).toHaveCount(1);
    await expect(tune.locator(".fx-readout")).toBeVisible();
    await page.goto("/l/cache-05");
    const choose = page.locator(".level-figure [data-figure]");
    await expect(choose).toHaveCount(1);
    await expect(choose.locator(".fx-readout")).toBeHidden();
    await context.close();
  });

  test("the 404 page shows the broken board, complete with JavaScript off", async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await page.goto("/no-such-page-here");
    const figure = page.locator(".broken-board [data-figure='notfound'] svg.fx-svg");
    await expect(figure).toHaveCount(1);
    expect((await figure.getAttribute("aria-label"))?.length).toBeGreaterThan(40);
    await context.close();
  });
});

test.describe("round 4 staged runs", () => {
  test("a challenge overview shows the stage strip, and the keys step the stages", async ({
    page,
  }) => {
    test.skip(!process.env.FIGURES_CHALLENGES, "Needs the challenge pages (PUBLIC_CHALLENGES=on).");
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/c/ad-clicks");
    const card = page.locator(".stage-figure [data-figure='stages']");
    await expect(card.locator("svg")).toHaveAttribute("data-stages", /\|/);
    await expect(card.locator("[data-fx-readout]")).toHaveText(/^Stage 5 of 5/);
    await live(card);
    await card.locator(".fx-stage").focus();
    await page.keyboard.press("Home");
    await expect(card.locator("[data-fx-readout]")).toHaveText(/^Stage 1 of 5 · 2 parts given/);
    await page.goto("/play/boss-shortener");
    await expect(page.locator(".stage-figure [data-figure='stages']")).toHaveCount(1);
  });

  test("the challenge list shows a static thumbnail on each card", async ({ browser }) => {
    test.skip(!process.env.FIGURES_CHALLENGES, "Needs the challenge pages (PUBLIC_CHALLENGES=on).");
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await page.goto("/challenges");
    const cards = page.locator(".challenge-list > ul > li");
    const count = await cards.count();
    expect(count).toBeGreaterThan(0);
    await expect(page.locator(".challenge-thumb[aria-hidden='true'] svg.fx-thumb")).toHaveCount(
      count,
    );
    await context.close();
  });
});

test.describe("round 4 account pages", () => {
  test("the rank figure draws near the screen and shares ranks", async ({ page }) => {
    test.skip(!process.env.FIGURES_ACCOUNTS, "Needs the account pages (PUBLIC_ACCOUNTS=on).");
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/ranks");
    const card = page.locator(".ranks-figure [data-figure='ranks']");
    await live(card);
    await expect(card.locator("[data-fx-readout]")).toHaveText(/rank 3 of 11 · .*: 3$/);
    await card.locator(".fx-stage").focus();
    await page.keyboard.press("ArrowRight");
    await expect(card.locator("[data-fx-readout]")).toHaveText(
      /Your score 880 · rank 3 of 11 · .*: 1$/,
    );
    await page.goto("/duel");
    const duel = page.locator(".duel-figure [data-figure='duel']");
    await live(duel);
    await duel.locator(".fx-stage").focus();
    await page.keyboard.press("Home");
    await expect(duel.locator("[data-fx-readout]")).toHaveText(
      /B has no cache · A scores 667 · B scores 0 · A wins/,
    );
  });
});
