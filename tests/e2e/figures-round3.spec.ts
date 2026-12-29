import { expect, type Locator, test } from "@playwright/test";

// Isometric figures, round 3: a figure on each /learn concept page that had none, and the same
// figure in the brief of levels whose first concept it teaches.

const concepts: [concept: string, kind: string][] = [
  ["latency", "tail"],
  ["deadlines", "timeout"],
  ["coordination", "lease"],
  ["transactions", "outbox"],
  ["indexing", "lookup"],
  ["storage", "disk"],
  ["recovery", "restore"],
  ["observability", "probes"],
  ["deployment", "canary"],
  ["transport", "streams"],
  ["cost", "bill"],
  ["data-models", "docs"],
  ["authorization", "approval"],
  ["cryptography", "envelope"],
  ["trust-boundaries", "reader"],
  ["data-pipelines", "batch"],
  ["model-quality", "skew"],
  ["inference", "decode"],
  ["distributed-compute", "embed"],
];

/** Each figure, one input, and the readout after it (reduced motion: the state shows at once). */
const inputs: Record<string, { keys: string[]; readout: RegExp }> = {
  tail: { keys: ["End"], readout: /Calls per page: 100 · 63% of pages wait 2\.0 s/ },
  timeout: { keys: ["ArrowLeft", "ArrowLeft"], readout: /Timeout 400 ms · 42 of 64 workers/ },
  lease: { keys: ["Space"], readout: /No fencing · lease 30 s · .*token 33: kept/ },
  outbox: { keys: ["Space"], readout: /No outbox · 10 orders · 8 events · 2 lost/ },
  lookup: { keys: ["Space"], readout: /Full scan · 1,000,000 rows read per query/ },
  disk: { keys: ["Space"], readout: /logs shipped off the host · 100 MB on the disk/ },
  restore: {
    keys: ["ArrowRight"],
    readout: /Backup every 15 minutes · RPO 15 minutes · RTO 11 hours/,
  },
  probes: { keys: ["Space"], readout: /disk 100% · the disk is the limit/ },
  canary: { keys: ["Space"], readout: /All at once · 100% of requests fail/ },
  streams: { keys: ["End"], readout: /HTTP\/3 · connections: 1 · .*180 ms/ },
  bill: { keys: ["Space"], readout: /1,500 req\/s · fast API · 1 host · 6 USD\/mo/ },
  docs: { keys: ["Space"], readout: /Documents · a read touches 1 place in 0\.3 ms/ },
  approval: { keys: ["Space"], readout: /Approval queue · 0 of 64 workers .* safe updates run/ },
  envelope: { keys: ["Space"], readout: /Each record calls · 20,000 key service calls\/s/ },
  reader: { keys: ["Space"], readout: /Agent reads pages · 24 of 100 attacks reach a tool/ },
  batch: { keys: ["End"], readout: /8 workers · 1 TB moves in 17 min/ },
  skew: { keys: ["Space"], readout: /One change feed · 0 of 16/ },
  embed: { keys: ["ArrowRight", "Space"], readout: /4 GPUs · batch 1 · job 3\.5 h · 9\.9 USD/ },
  decode: { keys: ["End"], readout: /Batch 64 · 3,636 tokens\/s · .*3\.5 s/ },
};

async function live(card: Locator) {
  await card.scrollIntoViewIfNeeded();
  await expect(card).toHaveAttribute("data-fx-live", "", { timeout: 15_000 });
}

test.describe("round 3 concept figures on /learn", () => {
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
      const text = (await card.locator("[data-fx-readout]").textContent()) ?? "";
      expect(text.length).toBeGreaterThan(8);
      expect(text).not.toMatch(/[{}]|NaN|undefined/);
      await expect(card.locator(".fx-stage")).not.toHaveAttribute("role", /.+/);
      await context.close();
    });

  test("every round 3 figure answers its control", async ({ page }) => {
    test.setTimeout(180_000);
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

  test("a round 3 figure draws its marks once it is on screen", async ({ page }) => {
    await page.goto("/learn/deployment");
    const card = page.locator('.learn-figure [data-figure="canary"]');
    await live(card);
    await expect(card.locator('[data-k="marks"] path').first()).toBeAttached({ timeout: 10_000 });
  });
});

test.describe("round 3 figures in the level brief", () => {
  test("a level shows the figure of its first concept; quiet types show no readout", async ({
    page,
    isMobile,
  }) => {
    test.skip(isMobile, "Phones show the brief figure in the brief sheet.");
    await page.goto("/play/wire-04");
    const fix = page.locator('.brief-figure [data-figure="streams"]').first();
    await expect(fix).toBeVisible();
    await expect(fix.locator(".fx-readout")).toBeVisible();
    // An Estimate keeps its concept figure under the answer, with no values on it. Order and
    // Choose levels show their cards and diagrams instead of a figure.
    await page.goto("/play/signal-14");
    const estimate = page.locator('.pz-figure .brief-figure [data-figure="disk"]').first();
    await expect(estimate).toBeVisible();
    await expect(estimate.locator(".fx-readout")).toBeHidden();
    await page.goto("/play/store-02");
    await expect(page.locator('.brief-figure [data-figure="lookup"]').first()).toBeVisible();
  });
});
