import AxeBuilder from "@axe-core/playwright";
import { expect, type Locator, type Page, test } from "@playwright/test";
import source from "../../packages/content/levels/signal/signal-01.json" with { type: "json" };
import { exportBoard, partSettings } from "./support/b-board";
import { addBoardPart, partsCatalog } from "./support/boards";
import { offlineOrigin } from "./support/offline-origin";

function fixture() {
  const board = source.given;
  return {
    schema: 1,
    catalogVersion: "1",
    snapshot: {
      meta: {
        schema: 1,
        catalogVersion: "1",
        priceTable: "2026-10",
        title: "Sandbox test",
        seed: "1",
        levelId: null,
        stageId: null,
        createdAt: "2026-10-03T00:00:00Z",
        routing: "trace",
      },
      nodes: Object.fromEntries(
        [...board.parts, ...board.zones].map((part, index) => {
          const { id, ...fields } = part;
          const props = { ...fields.props } as Record<string, unknown>;
          // Free boards use catalog capacity, not a level's fixed teaching measurement.
          delete props.readsPerVcpu;
          delete props.writesPerVcpu;
          return [
            id,
            {
              ...fields,
              props,
              locked: false,
              kind: "w" in fields ? "zone" : "part",
              label: "",
              z: String(index),
              v: 1,
            },
          ];
        }),
      ),
      links: Object.fromEntries(board.connections.map((link) => [link.id, { ...link, v: 1 }])),
    },
  };
}
async function openBoard(page: Page, origin = "") {
  await page.goto(`${origin}/sandbox`);
  await expect(page.getByRole("application")).toBeVisible();
  await page.getByLabel("Import board file").setInputFiles({
    name: "sandbox.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(fixture())),
  });
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board imported.");
}
async function settings(page: Page) {
  await page.getByRole("button", { name: "Test settings", exact: true }).click();
  return page.getByRole("complementary", { name: "Test settings" });
}
async function apply(panel: Locator) {
  await panel.getByRole("button", { name: "Apply settings", exact: true }).click();
  await expect(panel).not.toBeVisible();
}
async function run(page: Page, pass: boolean) {
  await page.getByRole("button", { name: "Run test", exact: true }).click();
  const report = page.getByRole("region", { name: "Sandbox results" });
  await expect(
    report.getByRole("heading", { name: pass ? "System passed" : "System failed", exact: true }),
  ).toBeVisible({ timeout: 30000 });
  return report;
}
async function exported(page: Page) {
  return (await exportBoard(page)).file;
}
const clock = (page: Page) => page.getByLabel("Simulation time");
/** Seconds on the simulation clock, from "4.2 s of 1:00" or "1:05 of 2:00". */
async function clockSeconds(page: Page) {
  const text = (await clock(page).textContent()) ?? "";
  const now = text.split(" of ")[0]?.trim() ?? "";
  const minutes = /^(\d+):(\d+)$/.exec(now);
  return minutes ? Number(minutes[1]) * 60 + Number(minutes[2]) : Number.parseFloat(now);
}
/** The Add part action. A live run locks edits, so it is disabled (and hidden on phones). */
const firstPart = (page: Page) => page.locator(".sandbox-add");
/**
 * The layout box of a phone sheet at rest. A sheet rises 24 px from behind the bar when it
 * opens, so its box is read after that motion ends.
 */
async function sheetBox(page: Page) {
  const sheet = page.locator(".sandbox-sheet");
  await sheet.evaluate((node) =>
    Promise.all(node.getAnimations().map((motion) => motion.finished)).then(() => true),
  );
  return sheet.boundingBox();
}

test("sandbox runs real traffic, checks limits and targets, and replays the result", async ({
  page,
}) => {
  await openBoard(page);
  const panel = await settings(page);
  await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("60");
  await panel.getByRole("spinbutton", { name: "Requests per second", exact: true }).fill("200");
  await panel.getByRole("spinbutton", { name: "Monthly budget (USD)", exact: true }).fill("0");
  await panel.getByRole("spinbutton", { name: "Maximum parts", exact: true }).fill("1");
  await panel.getByRole("button", { name: "Add target", exact: true }).click();
  await panel.getByRole("spinbutton", { name: "Target value", exact: true }).fill("0");
  await apply(panel);
  const report = await run(page, false);
  await expect(report.getByRole("row", { name: /^Requests / })).toContainText("1,200");
  await expect(report.getByRole("row", { name: /^Monthly budget / })).toContainText("Fail");
  await expect(report.getByRole("row", { name: /^Part limit / })).toContainText("Fail");
  await expect(report.getByRole("row", { name: /^p99 latency / })).toContainText("Fail");
  const replay = report.getByRole("slider", { name: "Replay time" });
  await replay.focus();
  await replay.press("Home");
  await expect(clock(page)).toHaveText("0.1 s of 6.0 s");
  await expect(report.getByLabel("Replay time value")).toHaveText("0.1 s");
  await replay.press("End");
  await expect(clock(page)).toHaveText("6.0 s of 6.0 s");
  await expect(report.getByLabel("Replay time value")).toHaveText("6.0 s");
  await report.getByText("Monthly invoice", { exact: true }).click();
  await expect(report.getByRole("row", { name: /^VPS 2 vCPU 8 GB/ })).toBeVisible();
  await report.getByRole("button", { name: "Close results" }).click();
  await settings(page);
  await panel.getByRole("spinbutton", { name: "Monthly budget (USD)", exact: true }).fill("");
  await panel.getByRole("spinbutton", { name: "Maximum parts", exact: true }).fill("");
  await panel.getByRole("spinbutton", { name: "Target value", exact: true }).fill("1000");
  await apply(panel);
  await run(page, true);
});

test("sandbox discards a closed draft and shows each millisecond tick", async ({ page }) => {
  await openBoard(page);
  let panel = await settings(page);
  await expect(panel).toContainText("Apply settings to keep your changes. Close drops them.");
  await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("25");
  await panel.getByRole("button", { name: "Close settings" }).click();
  await expect(page.getByRole("button", { name: "Test settings", exact: true })).toBeFocused();
  panel = await settings(page);
  await expect(panel.getByRole("spinbutton", { name: "Test length", exact: true })).toHaveValue(
    "600",
  );
  await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("3");
  await panel.getByRole("spinbutton", { name: "Step size", exact: true }).fill("0.001");
  await apply(panel);
  const report = await run(page, true);
  await expect(clock(page)).toHaveText("0.003 s of 0.003 s");
  await expect(report.getByLabel("Replay time value")).toHaveText("0.003 s");
  // The replay steps through each millisecond tick.
  const replay = report.getByRole("slider", { name: "Replay time" });
  await replay.focus();
  await replay.press("Home");
  await expect(clock(page)).toHaveText("0.001 s of 0.003 s");
  await replay.press("ArrowRight");
  await expect(clock(page)).toHaveText("0.002 s of 0.003 s");
  await expect(report.getByLabel("Replay time value")).toHaveText("0.002 s");
});

test("sandbox live controls pause, resume, change speed, and restart after a board edit", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await openBoard(page);
  const watch = page.getByRole("button", { name: "Watch live", exact: true });
  const pause = page.getByRole("button", { name: "Pause", exact: true });
  const speed = page.getByRole("combobox", { name: "Speed", exact: true });
  await expect(clock(page)).toBeHidden();
  await expect(speed).toHaveCount(0);
  await watch.click();
  await expect(speed).toBeVisible();
  await speed.selectOption("4");
  await expect.poll(() => clockSeconds(page), { timeout: 15_000 }).toBeGreaterThan(5);
  await expect(clock(page)).toContainText(" of 1:00");
  await expect(firstPart(page)).toBeDisabled();
  await expect
    .poll(() => page.getByRole("application").getAttribute("data-pulse-count").then(Number))
    .toBeGreaterThan(0);
  await pause.click();
  await expect(watch).toBeEnabled();
  await expect(speed).toHaveCount(0);
  const time = await clock(page).textContent();
  await expect(firstPart(page)).toBeEnabled();
  await page.waitForTimeout(300);
  await expect(clock(page)).toHaveText(time ?? "");
  // A second press resumes the same run from the paused time.
  await watch.click();
  await expect(clock(page)).not.toHaveText(time ?? "");
  await pause.click();
  await expect(watch).toBeEnabled();
  const before = await clockSeconds(page);
  expect(before).toBeGreaterThan(5);
  await addBoardPart(page, "Redis cache");
  await expect(clock(page)).toBeHidden();
  await expect(page.getByRole("application")).toHaveAttribute("data-pulse-count", "0");
  // After a board edit the next live run starts again from the beginning.
  await watch.click();
  await expect(clock(page)).toHaveAttribute("data-running", "true");
  await pause.click();
  await expect(watch).toBeEnabled();
  expect(await clockSeconds(page)).toBeLessThan(before);
  expect(errors).toEqual([]);
});

test("sandbox uses flat, spike, ramp, step, sine, and point traffic in the real engine", async ({
  page,
}) => {
  await openBoard(page);
  const counts: Record<string, number> = {};
  for (const curve of ["flat", "spike", "ramp", "step", "sine", "points"]) {
    const panel = await settings(page);
    await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("100");
    await panel.getByRole("combobox", { name: "Traffic curve" }).selectOption(curve);
    if (!["flat", "points"].includes(curve)) {
      await panel.getByRole("spinbutton", { name: "Curve start (s)" }).fill("2");
      await panel.getByRole("spinbutton", { name: "Curve duration (s)" }).fill("10");
      await panel.getByRole("spinbutton", { name: "Curve factor" }).fill("2");
    }
    if (curve === "points") {
      await panel.getByRole("button", { name: "Add point" }).click();
      await panel.getByRole("spinbutton", { name: "Point 1 rate" }).fill("200");
    }
    await apply(panel);
    const report = await run(page, true);
    counts[curve] = Number(
      (
        await report
          .getByRole("row", { name: /^Requests / })
          .getByRole("cell")
          .first()
          .innerText()
      ).replaceAll(",", ""),
    );
    await report.getByRole("button", { name: "Close results" }).click();
  }
  expect(counts.flat).toBe(1000);
  expect(counts.spike).toBe(1800);
  expect(counts.step).toBe(1800);
  expect(counts.ramp).toBeCloseTo(1495, 1);
  expect(counts.sine).toBeCloseTo(1000, 1);
  expect(counts.points).toBe(2000);
});

test("sandbox saves all traffic settings, multiple classes, and point curves in the board file", async ({
  page,
}) => {
  test.setTimeout(60_000);
  await openBoard(page);
  const panel = await settings(page);
  await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("80");
  await panel.getByRole("textbox", { name: "Seed", exact: true }).fill("18446744073709551615");
  await panel.getByRole("combobox", { name: "Traffic curve" }).selectOption("points");
  await panel.getByRole("button", { name: "Add point", exact: true }).click();
  await panel.getByRole("button", { name: "Add point", exact: true }).click();
  await panel.getByRole("spinbutton", { name: "Point 2 time (s)" }).fill("4");
  await panel.getByRole("spinbutton", { name: "Point 2 rate" }).fill("300");
  await panel.getByRole("checkbox", { name: "Responses contain private data" }).check();
  await panel.getByText("Data and tasks", { exact: true }).click();
  await panel.getByRole("textbox", { name: "Shared data name" }).fill("shared-data");
  for (const name of ["Key distribution", "Storage query", "Data retention", "Task workload"])
    await panel.getByRole("checkbox", { name, exact: true }).check();
  await panel.getByRole("combobox", { name: "Query kind" }).selectOption("full_text");
  await panel.getByRole("spinbutton", { name: "Input tokens", exact: true }).fill("500");
  await panel.getByRole("spinbutton", { name: "Output tokens", exact: true }).fill("250");
  await panel.getByRole("spinbutton", { name: "Priority (0 to 255)" }).fill("3");
  await panel.getByRole("button", { name: "Add traffic", exact: true }).click();
  const second = panel.locator(".sandbox-class").nth(1);
  await second.locator(":scope > summary").click();
  await second.getByRole("textbox", { name: "Traffic name" }).fill("writes");
  await second.getByRole("spinbutton", { name: "Read ratio (0 to 1)" }).fill("0");
  await panel.getByRole("combobox", { name: "Primary traffic" }).selectOption("writes");
  await apply(panel);
  await page.reload();
  await settings(page);
  await expect(panel.getByRole("combobox", { name: "Primary traffic" })).toHaveValue("writes");
  await expect(panel.getByRole("textbox", { name: "Seed", exact: true })).toHaveValue(
    "18446744073709551615",
  );
  await panel.getByRole("button", { name: "Close settings" }).click();
  const file = await exported(page);
  const data = file.snapshot.meta.sandbox;
  expect(data.traffic.primaryClass).toBe("writes");
  expect(data.traffic.classes[0]).toMatchObject({
    personalized: true,
    dataset: "shared-data",
    priority: 3,
    inputTokens: 500,
    outputTokens: 250,
    query: { kind: "full_text" },
    jobs: { durationSeconds: 1 },
    keys: { count: 10000 },
    retention: { totalSeconds: 86400 },
    rate: {
      curve: "points",
      points: [
        { at: 0, rate: 100 },
        { at: 4, rate: 300 },
      ],
    },
  });
  await settings(page);
  await panel.getByRole("button", { name: "Reset settings" }).click();
  await apply(panel);
  await page.getByLabel("Import board file").setInputFiles({
    name: "saved.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
  await settings(page);
  await expect(panel.getByRole("combobox", { name: "Primary traffic" })).toHaveValue("writes");
  await panel.locator(".sandbox-class").nth(1).locator(":scope > summary").click();
  await panel
    .locator(".sandbox-class")
    .nth(1)
    .getByRole("button", { name: "Remove traffic" })
    .click();
  await expect(panel.getByRole("combobox", { name: "Primary traffic" })).toHaveValue("requests");
  await apply(panel);
});

test("sandbox validates traffic points, names, seeds, and conflicting part limits", async ({
  page,
}) => {
  await openBoard(page);
  const panel = await settings(page);
  await panel.getByRole("textbox", { name: "Seed", exact: true }).fill("18446744073709551616");
  await panel.getByRole("button", { name: "Apply settings" }).click();
  await expect(panel.getByRole("alert")).toContainText("Seed");
  await expect(panel.getByRole("alert")).toBeFocused();
  await expect(panel.getByRole("alert")).toBeInViewport();
  await panel.getByRole("textbox", { name: "Seed", exact: true }).fill("1");
  await panel.getByRole("combobox", { name: "Traffic curve" }).selectOption("points");
  await panel.getByRole("button", { name: "Apply settings" }).click();
  await expect(panel.getByRole("alert")).toContainText("at least one traffic point");
  await panel.getByRole("button", { name: "Add point" }).click();
  await panel.getByRole("button", { name: "Add point" }).click();
  await panel.getByRole("spinbutton", { name: "Point 2 time (s)" }).fill("0");
  await panel.getByRole("button", { name: "Apply settings" }).click();
  await expect(panel.getByRole("alert")).toContainText("increasing order");
  await panel.getByRole("spinbutton", { name: "Point 2 time (s)" }).fill("10");
  await panel.getByRole("textbox", { name: "Traffic name" }).fill("Bad Name");
  await panel.getByRole("button", { name: "Apply settings" }).click();
  await expect(panel.getByRole("alert")).toContainText("lowercase");
  await panel.getByRole("textbox", { name: "Traffic name" }).fill("requests");
  await panel.getByText("Part limits", { exact: true }).click();
  await panel.getByRole("listbox", { name: "Allowed part types" }).selectOption("db.postgres");
  await panel.getByRole("listbox", { name: "Banned part types" }).selectOption("db.postgres");
  await panel.getByRole("button", { name: "Apply settings" }).click();
  await expect(panel.getByRole("alert")).toContainText("allowed and banned");
  await expect(panel.getByRole("alert")).toBeFocused();
  await expect(panel.getByRole("alert")).toBeInViewport();
  await panel.getByRole("button", { name: "Allow all types" }).click();
  await apply(panel);
  const report = await run(page, false);
  await expect(report.getByRole("row", { name: /^Banned part types/ })).toContainText("Fail");
});

test("sandbox handles a missing client and unsupported saved settings without losing the board", async ({
  page,
}) => {
  await page.goto("/sandbox");
  await expect(page.getByRole("application")).toBeVisible();
  await page.getByRole("button", { name: "Run test", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("Select a client");
  await openBoard(page);
  const file = fixture();
  Object.assign(file.snapshot.meta, { sandbox: { version: 2 } });
  await page.getByLabel("Import board file").setInputFiles({
    name: "future-test.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
  const panel = await settings(page);
  await expect(panel.getByRole("alert")).toContainText("newer app");
  await panel.getByRole("button", { name: "Close settings" }).click();
  expect((await exported(page)).snapshot.meta.sandbox).toEqual({ version: 2 });
  await settings(page);
  await panel.getByRole("button", { name: "Reset settings" }).click();
  await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("10");
  await apply(panel);
  await run(page, true);
});

test("sandbox rejects unknown regions and keeps the saved selection", async ({ page }) => {
  await openBoard(page);
  let panel = await settings(page);
  await panel.getByRole("textbox", { name: "Allowed regions" }).fill("us-east");
  await apply(panel);
  const saved = (await exported(page)).snapshot.meta.sandbox;
  panel = await settings(page);
  const input = panel.getByRole("textbox", { name: "Allowed regions" });
  await input.fill("eu-central, unknown");
  await panel.getByRole("button", { name: "Apply settings", exact: true }).click();
  await expect(panel.getByRole("alert")).toContainText("regions");
  await expect(input).toHaveValue("eu-central, unknown");
  await panel.getByRole("button", { name: "Close settings" }).click();
  expect((await exported(page)).snapshot.meta.sandbox).toEqual(saved);
  panel = await settings(page);
  await expect(panel.getByRole("textbox", { name: "Allowed regions" })).toHaveValue("us-east");
  await panel.getByRole("textbox", { name: "Allowed regions" }).fill(" , eu-central , ");
  await apply(panel);
  await page.reload();
  await expect(page.getByRole("application")).toBeVisible();
  panel = await settings(page);
  await expect(panel.getByRole("textbox", { name: "Allowed regions" })).toHaveValue("eu-central");
  await panel.getByRole("button", { name: "Reset settings" }).click();
  await expect(panel.getByRole("textbox", { name: "Allowed regions" })).toHaveValue("");
  await apply(panel);
  expect((await exported(page)).snapshot.meta.sandbox.limits.regions).toEqual([]);
});

test("sandbox applies fixed host, region, service, allowed-part, and edit limits", async ({
  page,
}) => {
  await openBoard(page);
  const panel = await settings(page);
  await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("10");
  await panel.getByRole("spinbutton", { name: "Maximum edits" }).fill("0");
  await panel.getByRole("textbox", { name: "Allowed regions" }).fill("us-east");
  await panel.getByRole("combobox", { name: "Managed services" }).selectOption("no");
  await panel.getByText("Part limits", { exact: true }).click();
  await panel
    .getByRole("listbox", { name: "Allowed part types" })
    .selectOption(["client.web", "svc.api.fast"]);
  await panel.getByText("Host limits", { exact: true }).click();
  await panel.getByRole("checkbox", { name: "Set fixed host limits" }).check();
  await panel.getByRole("spinbutton", { name: "RAM limit (GB)" }).fill("4");
  await apply(panel);
  const report = await run(page, false);
  for (const name of [/^Fixed hosts /, /^Allowed regions /, /^Allowed part types/, /^Edit limit /])
    await expect(report.getByRole("row", { name })).toContainText("Fail");
  await report.getByRole("button", { name: "Close results" }).click();
  await settings(page);
  await panel.getByRole("button", { name: "Reset settings" }).click();
  await apply(panel);
  await run(page, true);
});

test("sandbox exposes all host types as editable priced host zones", async ({ page }) => {
  await page.goto("/sandbox");
  await expect(page.getByRole("application")).toBeVisible();
  const catalog = await partsCatalog(page);
  await expect(catalog.locator(".catalog-part")).toHaveCount(111);
  const hosts = catalog.locator("details.catalog-family", { hasText: "Hosts and zones" });
  await expect(hosts.locator(".catalog-part")).toHaveCount(10);
  await hosts.locator("summary").click();
  await hosts.locator(".catalog-part").first().click();
  const settings = await partSettings(page, "Host");
  await settings.getByText("More settings", { exact: true }).click();
  const memory = settings.getByRole("spinbutton", { name: "Memory", exact: true });
  await memory.fill("24");
  await memory.press("Tab");
  await settings.getByRole("button", { name: "Close settings" }).click();
  const file = await exported(page);
  const nodes = Object.values(file.snapshot.nodes) as {
    type: string;
    kind: string;
    props: { ramGb: number; priceItem: string };
  }[];
  expect(nodes).toHaveLength(1);
  expect(nodes[0]).toMatchObject({ type: "zone.host", kind: "zone", props: { ramGb: 24 } });
  expect(nodes[0]?.props.priceItem).toMatch(/^host\./);
});

test("sandbox runs saved traffic after its origin stops", { tag: "@fixed-origin" }, async ({
  page,
}) => {
  const origin = await offlineOrigin();
  try {
    await openBoard(page, origin.url);
    const panel = await settings(page);
    await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("20");
    await apply(panel);
    await run(page, true);
    await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller)
        await new Promise<void>((resolve) =>
          navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
            once: true,
          }),
        );
    });
    await origin.stop();
    await page.reload();
    await settings(page);
    await expect(panel.getByRole("spinbutton", { name: "Test length", exact: true })).toHaveValue(
      "20",
    );
    await panel.getByRole("spinbutton", { name: "Requests per second", exact: true }).fill("250");
    await apply(panel);
    const report = await run(page, true);
    await expect(report.getByRole("row", { name: /^Requests / })).toContainText("500");
  } finally {
    await origin.stop();
  }
});

test("sandbox settings and results fit both themes with accessible controls", async ({
  page,
}, info) => {
  test.setTimeout(60_000);
  await openBoard(page);
  for (const colorScheme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    const panel = await settings(page);
    await expect(page.locator("html")).toHaveAttribute(
      "data-theme",
      colorScheme === "dark" ? "oxblood" : "white-mask",
    );
    await panel.getByRole("spinbutton", { name: "Test length", exact: true }).fill("20");
    if ((page.viewportSize()?.width ?? 0) < 640) {
      // Phones: the panel is a sheet over the bottom of the board. The board keeps its
      // size and the camera fits the part above the sheet.
      const surface = page.getByRole("application");
      const before = await surface.boundingBox();
      const sheet = await panel.boundingBox();
      expect((sheet?.y ?? 0) - (before?.y ?? 0)).toBeGreaterThan(175);
      await expect
        .poll(() =>
          page
            .locator(".sandbox-stage .board-app")
            .evaluate((element) =>
              getComputedStyle(element).getPropertyValue("--board-occluded-bottom"),
            ),
        )
        .toBe(`${Math.round(sheet?.height ?? 0)}px`);
      await panel.getByRole("button", { name: "Smaller panel" }).click();
      await expect
        .poll(async () => (await panel.boundingBox())?.height ?? 0)
        .toBeLessThan((sheet?.height ?? 0) - 70);
      expect((await surface.boundingBox())?.height).toBe(before?.height);
      await panel.getByRole("button", { name: "Larger panel" }).click();
      await expect
        .poll(async () => (await panel.boundingBox())?.height ?? 0)
        .toBeGreaterThan((sheet?.height ?? 0) - 2);
    }
    const ticks = panel.getByRole("spinbutton", { name: "Test length", exact: true });
    await ticks.focus();
    await expect
      .poll(async () => {
        const label = await ticks.locator("..").boundingBox();
        const actions = await panel.locator(".sandbox-form-actions").boundingBox();
        const sheet = await panel.boundingBox();
        return (
          !!label &&
          !!actions &&
          !!sheet &&
          label.y >= sheet.y &&
          label.y + label.height < actions.y
        );
      })
      .toBe(true);
    expect(
      (await new AxeBuilder({ page }).analyze()).violations.filter((issue) =>
        ["serious", "critical"].includes(issue.impact ?? ""),
      ),
    ).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    await page.screenshot({ path: info.outputPath(`sandbox-settings-${colorScheme}.png`) });
    await panel.getByRole("textbox", { name: "Seed", exact: true }).fill("18446744073709551616");
    await panel.getByRole("button", { name: "Apply settings" }).click();
    const error = panel.getByRole("alert");
    await expect(error).toContainText("Seed");
    await expect(error).toBeFocused();
    await expect(error).toBeInViewport();
    await page.screenshot({ path: info.outputPath(`sandbox-error-${colorScheme}.png`) });
    await panel.getByRole("textbox", { name: "Seed", exact: true }).fill("1");
    await apply(panel);
    const report = await run(page, true);
    expect(
      (await new AxeBuilder({ page }).analyze()).violations.filter((issue) =>
        ["serious", "critical"].includes(issue.impact ?? ""),
      ),
    ).toEqual([]);
    await page.screenshot({ path: info.outputPath(`sandbox-results-${colorScheme}.png`) });
    await report.getByRole("button", { name: "Close results" }).click();
  }
});

test("a blank sandbox shows one start line above the bar and focuses Add part", async ({
  page,
}) => {
  await page.goto("/sandbox");
  const add = page.getByRole("button", { name: "Add part", exact: true });
  await expect(add).toBeFocused();
  const line = page.getByText("Add a part to start.", { exact: true });
  await expect(line).toBeVisible();
  // The line sits right above the one bar, in the thumb zone.
  const bar = await page.getByRole("region", { name: "Simulation controls" }).boundingBox();
  const box = await line.boundingBox();
  if (!bar || !box) throw new Error("The bar and the start line need a layout box.");
  expect(box.y + box.height).toBeLessThanOrEqual(bar.y);
  expect(bar.y - (box.y + box.height)).toBeLessThan(40);
  // One filled action: Add part. Run test fills after the first part.
  await expect(page.locator(".btn-primary:visible")).toHaveCount(1);
  await expect(add).toHaveClass(/btn-primary/);
  await addBoardPart(page, "API server");
  const close = page.getByRole("button", { name: "Close parts", exact: true });
  if (await close.isVisible()) await close.click();
  await expect(line).toBeHidden();
  await expect(page.getByRole("button", { name: "Run test", exact: true })).toHaveClass(
    /btn-primary/,
  );
  await expect(page.locator(".btn-primary:visible")).toHaveCount(1);
});

test("phones keep the board free and open parts and settings as sheets above one bar", async ({
  page,
}) => {
  const size = page.viewportSize();
  test.skip(!size || size.width >= 900, "Wide screens keep the catalog beside the board.");
  if (!size) return;
  await page.goto("/sandbox");
  const board = page.getByRole("application", { name: "System board" });
  await expect(board).toBeVisible();
  const boardBox = await board.boundingBox();
  const bar = await page.getByRole("region", { name: "Simulation controls" }).boundingBox();
  if (!boardBox || !bar) throw new Error("The board and the bar need a layout box.");
  // The bar is the last thing on the screen; the board takes the space above it.
  expect(Math.round(bar.y + bar.height)).toBe(size.height);
  expect(boardBox.height).toBeGreaterThan(size.height * 0.55);
  await expect(page.getByRole("region", { name: "Parts" })).toHaveCount(0);
  const add = page.getByRole("button", { name: "Add part", exact: true });
  await add.click();
  const catalog = page.getByRole("region", { name: "Parts" });
  await expect(catalog).toBeVisible();
  const sheet = await sheetBox(page);
  if (!sheet) throw new Error("The parts sheet needs a layout box.");
  expect(sheet.y + sheet.height).toBeLessThanOrEqual(bar.y + 1);
  // A sheet never resizes the board host.
  expect((await board.boundingBox())?.height).toBe(boardBox.height);
  const search = catalog.getByRole("searchbox", { name: "Find a part" });
  expect((await search.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
  // Esc closes the sheet and gives focus back to Add part.
  await page.keyboard.press("Escape");
  await expect(catalog).toBeHidden();
  await expect(add).toBeFocused();
  // A new part is selected. Its settings open as a sheet from the selection bar.
  await addBoardPart(page, "API server");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  const settings = page.getByRole("region", { name: "API server settings", exact: true });
  await expect(settings).toBeVisible();
  const settingsBox = await sheetBox(page);
  const barNow = await page.getByRole("region", { name: "Simulation controls" }).boundingBox();
  expect((settingsBox?.y ?? 0) + (settingsBox?.height ?? 0)).toBeLessThanOrEqual(
    (barNow?.y ?? 0) + 1,
  );
  await page.getByRole("button", { name: "Close settings", exact: true }).click();
  await expect(settings).toBeHidden();
  await expect(page.getByRole("button", { name: "Settings", exact: true })).toBeFocused();
  // The page itself never scrolls, so a drag or a pinch on the board stays on the board.
  expect(
    await page.evaluate(() => ({
      x: document.documentElement.scrollWidth <= innerWidth,
      y: document.documentElement.scrollHeight <= innerHeight,
    })),
  ).toEqual({ x: true, y: true });
});
