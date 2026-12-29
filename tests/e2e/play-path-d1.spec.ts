import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import type { BoardSnapshot } from "../../packages/schema/src/index";
import { scoredRun } from "./support/c-board";
import { openLevelSettings } from "./support/path-core";
import {
  importStageBoard,
  nextStage,
  stageContent,
  stageMessages,
  startStages,
  testStage,
} from "./support/stage-flow";

/*
 * Path levels of engine round D1: the micro-batch control (fabric-05), the large Build board
 * (fabric-08), the city role (light-10) and the training-cluster challenge. The fixture
 * tests put a D1 level into the play island of a level that the page already has, so they
 * check the controls and the board only. The run tests need the D1 packs: they skip when
 * the level page is not there.
 */
// biome-ignore lint/suspicious/noExplicitAny: Fixture props are free JSON.
type Json = Record<string, any>;
const content = <T>(file: string): T =>
  JSON.parse(readFileSync(new URL(`../../packages/content/${file}`, import.meta.url), "utf8")) as T;
const message = (key: string) => (stageMessages as Record<string, string>)[key] ?? key;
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
/** Change the props of the island that has the prop `marker` (pathPolicy: the play island). */
function rewrite(html: string, change: (props: Json) => void, marker = "pathPolicy"): string {
  const found = new RegExp(`<astro-island[^>]*?\\sprops="([^"]*&quot;${marker}&quot;[^"]*)"`).exec(
    html,
  );
  if (!found?.[1]) throw new Error(`The island with ${marker} is missing.`);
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
/** The play island of `host` with the authored D1 level `id` in place of its own level. */
function d1Level(id: string, world: string) {
  return (props: Json) => {
    const level = content<Json>(`levels/${world}/${id}.json`);
    const policy = content<Json>(`path/${id}/board-policies.json`)[id];
    const extension = content<Json>(`path/${id}/extension.json`);
    const words = content<Json>(`text/en/levels/${world}/${id}.json`);
    const spec = props.level.spec;
    const version = spec.given.catalogVersion;
    for (const key of ["type", "given", "limits", "stars", "time", "traffic", "events", "lab"])
      if (key in level) spec[key] = level[key];
    delete spec.estimate;
    spec.targets = level.targets.map((row: Json) => ({
      metric: row.metric,
      min: row.min ?? null,
      max: row.max ?? null,
    }));
    props.level.boards = {};
    props.pathPolicy = {
      baseline: policy.baseline,
      controlMirrors: policy.controlMirrors,
      ...(policy.build ? { build: policy.build } : {}),
    };
    for (const board of [spec.given, props.pathPolicy.baseline]) board.catalogVersion = version;
    props.catalog = props.catalog.map((part: Json) => extension.parts[part.id] ?? part);
    for (const part of level.given.parts)
      if (!props.catalog.some((row: Json) => row.id === part.type))
        props.catalog.push(extension.parts[part.type]);
    props.words = {
      ...props.words,
      title: words.title,
      brief: words.brief,
      options: words.options,
    };
  };
}
async function openFixture(page: Page, host: string, change: (props: Json) => void) {
  await page.route(`**/play/${host}`, async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: rewrite(await response.text(), change) });
  });
  await page.goto(`/play/${host}`);
  await expect(page.locator(".play-run")).toBeVisible({ timeout: 60_000 });
  await openLevelSettings(page);
}
/** Open a level page; false when this build has no page for it (the D1 packs are missing). */
async function openLevel(page: Page, id: string): Promise<boolean> {
  const response = await page.goto(`/play/${id}`);
  if (!response || response.status() === 404) return false;
  await expect(page.locator(".play-run")).toBeVisible({ timeout: 60_000 });
  await openLevelSettings(page);
  return true;
}
/** The decisions panel. Phones show it in the settings sheet over the dock. */
const choices = (page: Page) =>
  page.getByRole("region", { name: message("play.path.choices"), exact: true });
async function noSideways(page: Page) {
  const width = await page.evaluate(() => ({
    scroll: document.documentElement.scrollWidth,
    inner: window.innerWidth,
  }));
  expect(width.scroll).toBeLessThanOrEqual(width.inner);
}

test.describe("micro-batches (fabric-05)", () => {
  test("the control starts at the authored count and takes whole numbers to its maximum", async ({
    page,
  }) => {
    await openFixture(page, "light-07", d1Level("fabric-05", "fabric"));
    const label = content<Json>("text/en/levels/fabric/fabric-05.json").options.microbatches;
    const field = page.getByRole("spinbutton", { name: label, exact: true });
    const slider = page.getByRole("slider", { name: label, exact: true });
    await expect(field).toHaveValue("4");
    await expect(slider).toHaveValue("4");
    await expect(slider).toHaveAttribute("max", "64");
    await field.fill("32");
    await expect(slider).toHaveValue("32");
    await expect(page.locator(".path-control output")).toHaveText("32");
    await field.fill("65");
    await expect(page.locator(".play-run")).toBeDisabled();
    await field.fill("16");
    await expect(page.locator(".play-run")).toBeEnabled();
    await noSideways(page);
  });

  test("32 micro-batches pass the level and 4 do not", async ({ page }) => {
    test.setTimeout(240_000);
    test.skip(!(await openLevel(page, "fabric-05")), "The D1 path packs are not built.");
    const field = page.locator(".path-control .path-number");
    await expect(field).toHaveValue("4");
    await scoredRun(page, false);
    await page.getByRole("button", { name: "Close report", exact: true }).click();
    await field.fill("32");
    await scoredRun(page, true);
  });
});

test.describe("large Build board (fabric-08)", () => {
  test("optional parts show as groups by server, by rail and by kind", async ({ page }) => {
    await openFixture(page, "metal-06", d1Level("fabric-08", "fabric"));
    const panel = choices(page);
    const server = panel.locator(".path-cluster").filter({ hasText: "Leaf, one per server" });
    const rail = panel.locator(".path-cluster").filter({ hasText: "Leaf, one per rail" });
    const spine = panel.locator(".path-cluster").filter({ hasText: "Spine" });
    await expect(server.locator(".path-cost").first()).toHaveText("8 of 8");
    await expect(rail.locator(".path-cost").first()).toHaveText("8 of 8");
    await expect(spine.locator(".path-cost").first()).toHaveText("3 of 3");
    // One checkbox removes a whole plan.
    await server.getByRole("checkbox").first().uncheck();
    await expect(server.locator(".path-cost").first()).toHaveText("0 of 8");
    // Each part stays one tap away.
    await rail.locator("summary").click();
    const rails = rail.locator("details .path-toggle");
    await expect(rails).toHaveCount(8);
    await expect(rails.first()).toContainText("Rail 1");
    await rails.first().getByRole("checkbox").uncheck();
    await expect(rail.locator(".path-cost").first()).toHaveText("7 of 8");
    await expect(rail.getByRole("checkbox").first()).toHaveJSProperty("indeterminate", true);
    // 64 ring edges: counts, with each slot behind a disclosure.
    const routes = panel.locator(".path-routes");
    await expect(routes.locator("li").filter({ hasText: "Slots with a route" })).toContainText(
      "56 of 64",
    );
    await expect(routes.locator("li").filter({ hasText: "Slots with no route" })).toContainText(
      "8",
    );
    await expect(routes.locator("details li")).toHaveCount(64);
    await noSideways(page);
  });

  test("the rail plan with one spine passes", async ({ page }) => {
    test.setTimeout(300_000);
    test.skip(!(await openLevel(page, "fabric-08")), "The D1 path packs are not built.");
    const panel = choices(page);
    await panel
      .locator(".path-cluster")
      .filter({ hasText: "Leaf, one per server" })
      .getByRole("checkbox")
      .first()
      .uncheck();
    await panel
      .locator(".path-cluster")
      .filter({ hasText: "Spine" })
      .getByRole("checkbox")
      .first()
      .uncheck();
    await expect(
      panel.locator(".path-routes li").filter({ hasText: "Slots with a route" }),
    ).toContainText("64 of 64");
    await scoredRun(page, true);
    await noSideways(page);
  });

  test("the brief and the goals show with JavaScript off", async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    const response = await page.goto("/play/fabric-08");
    test.skip(!response || response.status() === 404, "The D1 path packs are not built.");
    const words = content<Json>("text/en/levels/fabric/fabric-08.json");
    await expect(page.getByRole("heading", { level: 1 })).toContainText(words.title);
    await expect(page.getByText(words.brief).first()).toBeVisible();
    await noSideways(page);
    await context.close();
  });
});

test.describe("city role (light-10)", () => {
  test("the role of each city shows with the names of the level text", async ({ page }) => {
    await openFixture(page, "metal-06", d1Level("light-10", "light"));
    const section = choices(page).locator(".path-settings");
    await expect(section.locator("h3")).toHaveText("Role");
    await expect(section.locator("> ul li").filter({ hasText: "Replica" })).toContainText("6");
    await expect(section.locator("> ul li").filter({ hasText: "Users" })).toContainText("2");
    await section.locator("summary").click();
    await expect(section.locator("details li")).toHaveCount(8);
    // The role is fixed in this level: no list to change it.
    await expect(section.locator("select")).toHaveCount(0);
    // The level text names each leader site; the name says what the choice does.
    await expect(choices(page).locator(".path-knob select option").first()).toHaveText("New York");
  });
});

test.describe("D1 runs that need the packs", () => {
  test("light-10: the London leader with Paris passes", async ({ page }) => {
    test.setTimeout(240_000);
    test.skip(!(await openLevel(page, "light-10")), "The D1 path packs are not built.");
    const panel = choices(page);
    // The optional parts in policy order: Singapore, then Paris.
    await panel.locator(".path-group .path-toggle").first().getByRole("checkbox").uncheck();
    await panel.locator(".path-knob select").selectOption("london");
    await scoredRun(page, true);
  });

  test("metal-04: an 8 MiB share per core passes", async ({ page }) => {
    test.setTimeout(240_000);
    test.skip(!(await openLevel(page, "metal-04")), "The D1 path packs are not built.");
    await page.locator('.path-choice input[value="metal04.share.8m"]').check();
    await scoredRun(page, true);
  });
});

/**
 * The native proof of the burn-in pack of a Path challenge (trading-link-burn-in): the
 * reports of the CLI for the final reference design and the final naive board under the
 * burn-in faults. Null when the packs of this build have no burn-in pack.
 */
function burnInProof(id: string): Json | null {
  const root = new URL("../../apps/web/public/packs/", import.meta.url);
  let index: { packs: { path: string }[] };
  try {
    index = JSON.parse(readFileSync(new URL("path-builds.json", root), "utf8"));
  } catch {
    return null;
  }
  for (const row of index.packs) {
    const folder = new URL(row.path.replace(/manifest\.json$/u, ""), root);
    const proof = JSON.parse(readFileSync(new URL("path-author-proof.json", folder), "utf8"));
    if (proof.levelIds?.[0] === `${id}-burn-in`) return proof as Json;
  }
  return null;
}
/** Run the stage (or the burn-in) and compare what the page shows with the report of the CLI. */
async function expectReport(page: Page, button: string, report: Json) {
  await page.getByRole("button", { name: message(button), exact: true }).click();
  const verdict = page.locator(`.challenge-actions > output[data-pass="${report.pass}"]`);
  await expect(verdict).toBeVisible({ timeout: 180_000 });
  await expect(verdict).toContainText(`${report.stars}/3`);
  const limits = (report.limits as Json[]).filter((limit) => !limit.pass);
  const rows = page.locator(".stage-result .stage-targets > li");
  await expect(rows).toHaveCount(report.targets.length + limits.length);
  for (const [index, target] of (report.targets as Json[]).entries()) {
    await expect(rows.nth(index)).toHaveAttribute("data-pass", String(target.pass));
    await expect(rows.nth(index)).toContainText(message(`report.metric.${target.metric}`));
  }
  for (const [index, limit] of limits.entries())
    if (String(limit.textKey).startsWith("sim.path."))
      await expect(rows.nth(report.targets.length + index)).toContainText(
        message(`play.path.limit.${String(limit.textKey).slice("sim.path.".length)}`),
      );
}

/** A Path challenge page: JS off shows each stage; JS on plays each stage. */
for (const id of ["training-cluster", "trading-link"] as const) {
  test.describe(`${id} challenge`, () => {
    const words = stageContent<Json>(`text/en/challenges/${id}.json`);
    const stages = Object.keys(words.stages as Record<string, Json>);

    test("the stages show with JavaScript off", async ({ browser }) => {
      const context = await browser.newContext({ javaScriptEnabled: false });
      const page = await context.newPage();
      const response = await page.goto(`/c/${id}`);
      test.skip(!response || response.status() === 404, "The challenge page is not built.");
      await expect(page.getByRole("heading", { level: 1, name: words.title })).toBeVisible();
      for (const stage of stages)
        await expect(page.getByText(words.stages[stage].title).first()).toBeVisible();
      await noSideways(page);
      await context.close();
    });

    test("the reference board passes each stage and the burn-in as in the CLI", async ({
      page,
    }) => {
      test.setTimeout(1_200_000);
      const response = await page.goto(`/c/${id}`);
      test.skip(!response || response.status() === 404, "The challenge page is not built.");
      const proof = burnInProof(id);
      expect(proof, "The Path packs have the burn-in pack.").not.toBeNull();
      await startStages(page);
      for (const [index, stage] of stages.entries()) {
        await expect(page.locator(".challenge-stage h2")).toHaveText(words.stages[stage].title);
        // Each Path stage shows its Build choices.
        await expect(page.locator(".stage-path .path-build")).toBeVisible();
        if (index === 0) await testStage(page, false);
        await importStageBoard(page, content<BoardSnapshot>(`challenges/${id}.${stage}.ref.json`));
        await testStage(page, true);
        await noSideways(page);
        await nextStage(page);
      }
      // The burn-in runs the final design from its own Path pack: the CLI result.
      await expect(page.locator('.challenge-stage[data-stage="burn-in"]')).toBeVisible();
      await expectReport(page, "challenge.burnIn", proof?.reference);
      const final = page.locator('.stage-final p[data-pass="true"]');
      await expect(final).toBeVisible();
      await noSideways(page);
      // A reload checks each saved stage and the burn-in result again.
      await page.reload();
      const resume = page.locator(".challenge-overview > button");
      await expect(resume).toBeEnabled({ timeout: 180_000 });
      await resume.click();
      await expect(final).toBeVisible({ timeout: 60_000 });
    });

    test("the naive board of the last stage fails the burn-in as in the CLI", async ({ page }) => {
      test.setTimeout(600_000);
      const proof = burnInProof(id);
      expect(proof, "The Path packs have the burn-in pack.").not.toBeNull();
      const last = stages.at(-1) as string;
      // No final design that passes the last stage fails the burn-in, so the stage flow
      // cannot reach it with a failing board. This page plays the burn-in pack as its only
      // stage instead, and the naive board of the last stage runs on it.
      await page.route(`**/c/${id}`, async (route) => {
        const response = await route.fetch();
        const body = rewrite(
          await response.text(),
          (props) => {
            const challenge = props.challenge;
            const stage = challenge.spec.stages.find((row: Json) => row.id === last);
            stage.level.id = `${id}-burn-in`;
            challenge.spec.stages = [stage];
            challenge.stages = { [last]: { ...challenge.stages[last], spec: stage.level } };
          },
          "pathStages",
        );
        await route.fulfill({ response, body });
      });
      const response = await page.goto(`/c/${id}`);
      test.skip(!response || response.status() === 404, "The challenge page is not built.");
      await startStages(page);
      await importStageBoard(page, content<BoardSnapshot>(`challenges/${id}.${last}.naive.json`));
      await expectReport(page, "challenge.submit", proof?.naive);
      await noSideways(page);
    });
  });
}

test("training-cluster: the knobs of the Build choices pass all 4 stages", async ({ page }) => {
  test.setTimeout(900_000);
  const response = await page.goto("/c/training-cluster");
  test.skip(!response || response.status() === 404, "The challenge page is not built.");
  await startStages(page);
  const layout = page.locator("#path-knob-tcJobxxxxxxx-layout");
  const checkpoint = page.locator("#path-knob-tcJobxxxxxxx-checkpoint");
  // The knob values of the reference designs (content/challenges/training-cluster.sN.ref.json).
  const plan: [string, string][] = [
    ["tp8-a", "sync-every-100"],
    ["tp8-dp4", "sync-every-100"],
    ["tp8-dp4", "async-every-25"],
    ["tp8-swap-b", "async-every-25"],
  ];
  for (const [index, [value, save]] of plan.entries()) {
    await layout.selectOption(value);
    await checkpoint.selectOption(save);
    await expect(layout).toHaveValue(value);
    await testStage(page, true);
    if (index < plan.length - 1) await nextStage(page);
  }
});
