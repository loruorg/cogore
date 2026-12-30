import { expect, type Page, test } from "@playwright/test";
import { openLevelSettings } from "./support/path-core";

// These fixtures intercept requests that the service worker can otherwise answer.
test.use({ serviceWorkers: "block" });

/*
 * Path Build choices, Fix edit count, Survive wave boards and the Profile control.
 * No authored level uses these features yet, so each test turns a real Path level into a
 * fixture level: it rewrites the props of the play island before the page starts. The
 * grader keeps the authored level, so these tests check the controls and the board only.
 */
// biome-ignore lint/suspicious/noExplicitAny: Fixture props are free JSON.
type Json = Record<string, any>;
const decode = (value: [number, unknown]): unknown => {
  const [type, item] = value;
  if (type === 0)
    return item !== null && typeof item === "object"
      ? Object.fromEntries(
          Object.entries(item).map(([k, v]) => [k, decode(v as [number, unknown])]),
        )
      : item;
  if (type === 1) return (item as [number, unknown][]).map(decode);
  throw new Error(`Unknown prop type ${type}`);
};
const encode = (value: unknown): [number, unknown] =>
  Array.isArray(value)
    ? [1, value.map(encode)]
    : value !== null && typeof value === "object"
      ? [0, Object.fromEntries(Object.entries(value).map(([k, v]) => [k, encode(v)]))]
      : [0, value];
const fromHtml = (text: string) =>
  text
    .replaceAll("&quot;", '"')
    .replaceAll("&#39;", "'")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&");
function rewrite(html: string, change: (props: Json) => void): string {
  const found = /<astro-island[^>]*?\sprops="([^"]*&quot;pathPolicy&quot;[^"]*)"/.exec(html);
  if (!found?.[1]) throw new Error("The Path play island is missing.");
  const raw = JSON.parse(fromHtml(found[1])) as Record<string, [number, unknown]>;
  const props = Object.fromEntries(Object.entries(raw).map(([k, v]) => [k, decode(v)])) as Json;
  change(props);
  const text = JSON.stringify(
    Object.fromEntries(Object.entries(props).map(([k, v]) => [k, encode(v)])),
  )
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;");
  const start = found.index + found[0].length - found[1].length - 1;
  return `${html.slice(0, start)}${text}${html.slice(start + found[1].length)}`;
}
async function openFixture(page: Page, id: string, change: (props: Json) => void) {
  await page.route(`**/play/${id}`, async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: rewrite(await response.text(), change) });
  });
  await page.goto(`/play/${id}`);
  await expect(page.locator(".play-run")).toBeVisible({ timeout: 60_000 });
}

const zone = {
  id: "lightOps0001",
  type: "zone.region",
  x: 700,
  y: 280,
  w: 200,
  h: 140,
  parent: null,
  props: { detector: "slow" },
  locked: false,
};
const detector = {
  owner: "lightOps0001",
  prop: "detector",
  values: {
    slow: { detectPs: "20000000000" },
    fast: { detectPs: "1000000000", routes: [{ slot: "microwave", routeId: "glass" }] },
  },
};
function level(props: Json, type: string) {
  const spec = props.level.spec;
  delete spec.estimate;
  spec.type = type;
  props.level.boards = {};
  for (const board of [spec.given, props.pathPolicy.baseline]) board.zones = [{ ...zone }];
  return spec;
}
/** light-01 assets: optional towers at 900 USD/mo, a candidate microwave link, a knob. */
function buildLevel(props: Json) {
  const spec = level(props, "build");
  spec.targets = [{ metric: "p50", min: null, max: 5 }];
  const microwave = spec.given.connections.find((link: Json) => link.id === "lightRadioC1");
  for (const board of [spec.given, props.pathPolicy.baseline])
    board.connections = board.connections.filter((link: Json) => link.id !== "lightRadioC1");
  props.pathPolicy.build = {
    optionalParts: ["lightRadio01", "lightRadio02"],
    candidateConnections: [
      { connection: microwave, segmentId: "microwaveWire", length: "explicit" },
    ],
    routes: [{ slot: "microwave", routeIds: ["microwave", "glass"] }],
    knobs: [detector],
    prices: [{ partType: "geo.tower", prop: "altitudeMm", value: "100000", usdPerMonth: 900 }],
  };
}
function fixLevel(props: Json) {
  const spec = level(props, "fix");
  spec.targets = [{ metric: "availability", min: 0.9, max: null }];
  spec.limits.maxEdits = 1;
  props.pathPolicy.build = { knobs: [detector] };
}
function surviveLevel(props: Json) {
  const spec = level(props, "survive");
  spec.targets = [{ metric: "p50", min: null, max: 8 }];
  spec.time = { ticks: 50, tickSeconds: 1 };
  spec.survive = {
    requiredSloFraction: 0.9,
    waves: [
      { at: 0, duration: 20, rateFactor: 1, budgetGrant: 0, buildSeconds: 0, events: [] },
      { at: 20, duration: 30, rateFactor: 1, budgetGrant: 0, buildSeconds: 5, events: [] },
    ],
  };
  props.pathPolicy.build = { knobs: [detector] };
}

const board = (page: Page) => page.locator("#board-structure");

test("Build choices remove and restore parts, draw a link and set a knob", async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => {
    // The fixture rewrites the page data, so hydration warns (production builds give #418/#423/#425).
    if (!/Hydration|Minified React error #4(18|23|25)/u.test(error.message))
      errors.push(error.message);
  });
  await openFixture(page, "light-01", buildLevel);
  await openLevelSettings(page);
  await expect(board(page)).toHaveAttribute("data-parts", "4");
  await expect(board(page)).toHaveAttribute("data-connections", "1");
  const tower = page.getByRole("checkbox", { name: /^Radio tower 1\s*900 USD\/mo$/u });
  const link = page.getByRole("checkbox", { name: /^Radio tower 1 to Radio tower 2/u });
  const routes = page.locator(".path-routes li");
  await expect(routes).toHaveText([/^Microwave\s*Not complete$/u, /^Glass\s*In use$/u]);
  await link.check();
  await expect(board(page)).toHaveAttribute("data-connections", "2");
  await expect(routes).toHaveText([/^Microwave\s*In use$/u, /^Glass\s*Backup$/u]);
  // A removed tower takes the drawn link with it, and the link waits for both towers.
  await tower.uncheck();
  await expect(board(page)).toHaveAttribute("data-parts", "3");
  await expect(board(page)).toHaveAttribute("data-connections", "1");
  await expect(link).toBeDisabled();
  await expect(link).not.toBeChecked();
  await tower.check();
  await expect(board(page)).toHaveAttribute("data-parts", "4");
  await expect(link).toBeEnabled();
  await link.check();
  // The knob value with a preferred route puts glass first.
  const knob = page.getByLabel("Region: Detector", { exact: true });
  await knob.selectOption("fast");
  await expect(knob).toHaveValue("fast");
  await expect(routes).toHaveText([/^Glass\s*In use$/u, /^Microwave\s*Backup$/u]);
  // Undo goes back one choice at a time.
  await page.getByRole("button", { name: "Undo", exact: true }).first().click();
  await expect(knob).toHaveValue("slow");
  await expect(board(page)).toHaveAttribute("data-connections", "2");
  expect(errors).toEqual([]);
});

test("Fix shows the edits against the limit", async ({ page }) => {
  test.setTimeout(120_000);
  await openFixture(page, "light-01", fixLevel);
  await openLevelSettings(page);
  const edits = page.locator(".path-edits");
  await expect(edits).toHaveText(/Edits\s*0 of 1/u);
  const knob = page.getByLabel("Region: Detector", { exact: true });
  await knob.selectOption("fast");
  await expect(edits).toHaveText(/Edits\s*1 of 1/u);
  await expect(edits).not.toHaveAttribute("data-over");
  await knob.selectOption("slow");
  await expect(edits).toHaveText(/Edits\s*0 of 1/u);
});

test("Survive keeps one board for each wave", async ({ page }) => {
  test.setTimeout(120_000);
  await openFixture(page, "light-01", surviveLevel);
  await openLevelSettings(page);
  const wave = page.getByRole("combobox", { name: "Build for", exact: true });
  await expect(wave.locator("option")).toHaveText(["Wave 1: at 0:00", "Wave 2: at 0:20"]);
  const knob = page.getByLabel("Region: Detector", { exact: true });
  await wave.selectOption("1");
  await knob.selectOption("fast");
  await page.getByRole("button", { name: "Save wave 2", exact: true }).click();
  await expect(page.locator(".play-status")).toHaveText("Wave 2 saved.");
  await wave.selectOption("0");
  await expect(knob).toHaveValue("slow");
  await wave.selectOption("1");
  await expect(knob).toHaveValue("fast");
});

test("a Tune level picks a hardware profile and keeps it after reload", async ({ page }) => {
  test.setTimeout(120_000);
  await openFixture(page, "metal-01", (props) => level(props, "tune"));
  await openLevelSettings(page);
  const fast = page.getByRole("radio", { name: "NVMe read 75 µs", exact: true });
  const slow = page.getByRole("radio", { name: "NVMe read 100 µs", exact: true });
  await expect(slow).toBeChecked();
  await fast.check();
  await expect(fast).toBeChecked();
  await page.reload();
  await expect(page.locator(".play-run")).toBeVisible({ timeout: 60_000 });
  await openLevelSettings(page);
  await expect(page.getByRole("radio", { name: "NVMe read 75 µs", exact: true })).toBeChecked({
    timeout: 60_000,
  });
});

test("phones open the command palette from the play menu", async ({ page, isMobile }) => {
  test.skip(!isMobile, "Wide screens use the keyboard shortcut.");
  test.setTimeout(120_000);
  await openFixture(page, "light-01", buildLevel);
  await page.getByRole("button", { name: "More actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Commands", exact: true }).click();
  await expect(
    page.getByRole("combobox", { name: "Search commands and parts", exact: true }),
  ).toBeVisible();
});

test.describe("sandbox", () => {
  test.use({ serviceWorkers: "allow" });
  test("phones open the command palette from the sandbox menu", async ({ page, isMobile }) => {
    test.skip(!isMobile, "Wide screens use the keyboard shortcut.");
    test.setTimeout(120_000);
    await page.goto("/sandbox");
    await page.getByText("Board file", { exact: true }).first().click();
    await page.getByRole("button", { name: "Commands", exact: true }).click();
    await expect(
      page.getByRole("combobox", { name: "Search commands and parts", exact: true }),
    ).toBeVisible();
  });
});
