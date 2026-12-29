import { expect, type Locator, type Page, test } from "@playwright/test";

// Isometric figures, round 2: concept figures on /learn, the chip on /numbers and in the
// brief of memory levels, the datacenter floor, and the failed part in a test report.

const concepts: [concept: string, kind: string][] = [
  ["memory-hierarchy", "chip"],
  ["failure-domains", "datacenter"],
  ["partitioning", "ring"],
  ["consistency", "quorum"],
  ["backpressure", "valve"],
  ["retries", "retries"],
  ["authentication", "bucket"],
  ["idempotency", "dedupe"],
  ["bandwidth", "link"],
  ["freshness", "ttl"],
];

/** Each figure, one input, and the readout after it (reduced motion: the state shows at once). */
const inputs: Record<string, { keys: string[]; readout: RegExp }> = {
  chip: { keys: ["Home"], readout: /L1 cache · 1 ns/ },
  datacenter: { keys: ["Space", "Space"], readout: /2 of 3 replicas up · load served/ },
  ring: { keys: ["ArrowRight"], readout: /4 to 5 nodes/ },
  quorum: { keys: ["ArrowLeft"], readout: /R 2 of 5 · a read can miss/ },
  valve: { keys: ["End"], readout: /Buffer 100,000 jobs · last job waits 100\.0 s/ },
  retries: { keys: ["Space"], readout: /with jitter/ },
  bucket: { keys: ["End"], readout: /Limit 1,000\/s/ },
  dedupe: { keys: ["Space"], readout: /13 payments applied · 3 charged twice/ },
  link: { keys: ["Space"], readout: /1,600 of 10,000 Mbps/ },
  ttl: { keys: ["Home"], readout: /TTL 30 seconds/ },
};

async function live(card: Locator) {
  await card.scrollIntoViewIfNeeded();
  await expect(card).toHaveAttribute("data-fx-live", "", { timeout: 15_000 });
}

async function readout(card: Locator) {
  return (await card.locator("[data-fx-readout]").textContent()) ?? "";
}

test.describe("concept figures on /learn", () => {
  for (const [concept, kind] of concepts)
    test(`${concept} shows the ${kind} figure, complete with JavaScript off`, async ({
      browser,
    }) => {
      const context = await browser.newContext({ javaScriptEnabled: false });
      const page = await context.newPage();
      await page.goto(`/learn/${concept}`);
      const card = page.locator(`.learn-figure [data-figure="${kind}"]`);
      await expect(card).toHaveCount(1);
      const svg = card.locator("svg.fx-svg");
      await expect(svg).toHaveAttribute("role", "img");
      expect((await svg.getAttribute("aria-label"))?.length).toBeGreaterThan(80);
      const text = await readout(card);
      expect(text.length).toBeGreaterThan(8);
      expect(text).not.toMatch(/[{}]|NaN|undefined/);
      await expect(card.locator(".fx-stage")).not.toHaveAttribute("role", /.+/);
      await context.close();
    });

  test("every new figure answers its control", async ({ page }) => {
    test.setTimeout(120_000);
    await page.emulateMedia({ reducedMotion: "reduce" });
    for (const [concept, kind] of concepts) {
      await page.goto(`/learn/${concept}`);
      const card = page.locator(`.learn-figure [data-figure="${kind}"]`);
      await live(card);
      const stage = card.locator(".fx-stage");
      await expect(stage).toHaveAttribute("tabindex", "0");
      const box = await stage.boundingBox();
      expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
      await stage.focus();
      const input = inputs[kind];
      if (!input) throw new Error(`No input for ${kind}`);
      for (const key of input.keys) await page.keyboard.press(key);
      await expect(card.locator("[data-fx-readout]"), kind).toHaveText(input.readout);
    }
  });

  test("a figure draws its marks once it is on screen", async ({ page }) => {
    await page.goto("/learn/retries");
    const card = page.locator('.learn-figure [data-figure="retries"]');
    await live(card);
    const marks = card.locator('[data-k="marks"] path');
    await expect(marks.first()).toBeAttached({ timeout: 10_000 });
  });
});

test.describe("chip figure", () => {
  test("the numbers page shows the chip under the ladder with the same times", async ({ page }) => {
    await page.goto("/numbers");
    // Far below the fold: the device draws it when it comes near the screen.
    const slot = page.locator('[data-figure-slot="numbers-chip"]');
    await slot.scrollIntoViewIfNeeded();
    const card = slot.locator('[data-figure="chip"]');
    await expect(card).toHaveCount(1, { timeout: 15_000 });
    await expect(card.locator("[data-fx-readout]")).toHaveText("NVMe drive · 75 µs per read");
    const flash = page.locator('tr[data-step="flash"] td').first();
    await expect(flash).toContainText("75");
  });

  test("memory levels show the chip in the brief; other node levels the server board", async ({
    page,
    isMobile,
  }) => {
    test.skip(isMobile, "Phones show the brief figure in the brief sheet.");
    await page.goto("/play/metal-01");
    await expect(page.locator('.brief-figure [data-figure="chip"]').first()).toBeVisible();
    await page.goto("/play/metal-06");
    await expect(page.locator('.brief-figure [data-figure="one-machine"]').first()).toBeVisible();
  });
});

test.describe("datacenter floor", () => {
  test("datacenter levels show the floor in the brief", async ({ page, isMobile }) => {
    test.skip(isMobile, "Phones show the brief figure in the brief sheet.");
    for (const id of ["metal-11", "metal-14"]) {
      await page.goto(`/play/${id}`);
      await expect(page.locator('.brief-figure [data-figure="datacenter"]').first()).toBeVisible();
    }
  });
});

test.describe("failed part in the report", () => {
  async function failedRun(page: Page) {
    await page.goto("/play/wire-04");
    const play = page.getByRole("region", { name: "Play level", exact: true });
    await expect(play).toBeVisible({ timeout: 30_000 });
    await play.getByRole("application", { name: "System board", exact: true }).focus();
    await page.keyboard.press("Control+Enter");
    const report = page.locator(".play-report");
    await expect(report.locator(".report-verdict")).toHaveText(/^Failed$/, { timeout: 30_000 });
    return report;
  }

  test("a failed run draws the part that broke first after the report text", async ({ page }) => {
    const report = await failedRun(page);
    // The text and the main action are there at once; the figure is drawn on the device.
    await expect(report.locator(".report-actions .btn-primary")).toBeVisible();
    const slot = report.locator(".report-figure");
    await expect(slot).toHaveCount(1);
    await slot.scrollIntoViewIfNeeded();
    const card = slot.locator('[data-figure="failed"]');
    await expect(card).toHaveCount(1, { timeout: 15_000 });
    await expect(card.locator("svg.fx-svg")).toHaveAttribute("role", "img");
    await expect(card.locator("[data-fx-readout]")).toHaveText(/\d|at \d/);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
  });
});
