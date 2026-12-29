import { expect, type Page, test } from "@playwright/test";
import { createDocument, exportDocument } from "../../packages/board/src/doc/document";
import { physicsBoard } from "../../packages/board/src/doc/physics.fixture";
import type { BoardFile } from "../../packages/board/src/doc/schema";
import type { BoardSnapshot } from "../../packages/schema/src";
import { boardFile, exportBoard } from "./support/a2-board-file";
import { physicsDocumentOrigin } from "./support/physics-document-origin";

declare global {
  interface Window {
    physicsFixture: { imports(): number; simulation(): BoardSnapshot; canonical(): string };
  }
}

const media = ["dac", "smf", "mmf", "hcf", "air", "vacuum"] as const;
const regions = [
  "eu-central",
  "eu-west",
  "us-east",
  "us-west",
  "ap-northeast",
  "ap-southeast",
  "sa-east",
  "au-east",
];
let origin: Awaited<ReturnType<typeof physicsDocumentOrigin>>;
test.beforeAll(async () => {
  origin = await physicsDocumentOrigin();
});
test.afterAll(async () => {
  await origin?.close();
});

function file(): BoardFile {
  const doc = createDocument(physicsBoard(), {
    title: "Physical board",
    createdAt: "2026-10-01T00:00:00.000Z",
  });
  try {
    return exportDocument(doc);
  } finally {
    doc.destroy();
  }
}

function validFile(): BoardFile {
  const value = file();
  const link = value.snapshot.links.wire;
  const part = value.snapshot.nodes.a;
  const zone = value.snapshot.nodes.region;
  if (!link || !part || !zone) throw Error("The physical document fixture is incomplete.");
  for (const [index, medium] of media.entries()) {
    const lengths = [0, 0.000001, 1.234567, 20, 999999999.999999, 1_000_000_000];
    value.snapshot.links[`wire${index}`] = { ...link, medium, lengthM: lengths[index] as number };
  }
  value.snapshot.links.mediumOnly = { ...link, medium: "smf" };
  value.snapshot.links.lengthOnly = { ...link, lengthM: 0 };
  for (const [index, region] of regions.entries()) {
    value.snapshot.nodes[`region${index}`] = { ...zone, x: index * 600, props: { region } };
    value.snapshot.nodes[`part${index}`] = {
      ...part,
      x: index * 600 + 48,
      parent: `region${index}`,
      props: { region },
    };
  }
  return value;
}

async function importFile(page: Page, value: BoardFile, error?: RegExp) {
  const imports = await page.evaluate(() => window.physicsFixture.imports());
  // JSON can carry negative zero. The imported CRDT and the next export must use zero.
  const text = JSON.stringify(value).replaceAll(/"lengthM":0(?=[,}])/g, '"lengthM":-0');
  await page.getByLabel("Import board file").setInputFiles({
    name: "physical.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(text),
  });
  await expect.poll(() => page.evaluate(() => window.physicsFixture.imports())).toBe(imports + 1);
  await expect(page.getByLabel("Board status")).toHaveText(error ?? "Board imported.");
}

async function saveAndReload(page: Page) {
  await boardFile(page, "Save");
  await expect(page.getByLabel("Board status")).toHaveText("Board saved.");
  await page.reload();
  await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
}

for (const theme of ["dark", "light"]) {
  test(`${theme}: physical fields survive import, IndexedDB save, reload, export, and simulation input`, async ({
    page,
  }, testInfo) => {
    await page.goto(`${origin.url}/?theme=${theme}`);
    await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
    const value = validFile();
    await importFile(page, value);
    expect(await exportBoard(page)).toEqual(value);
    await saveAndReload(page);
    expect(await exportBoard(page)).toEqual(value);
    const board = await page.evaluate(() => window.physicsFixture.simulation());
    for (const [id, link] of Object.entries(value.snapshot.links)) {
      const saved = board.connections.find((item) => item.id === id);
      expect(saved).toBeDefined();
      expect(saved?.medium).toBe(link.medium);
      expect(saved?.lengthM).toBe(link.lengthM);
      expect(Object.hasOwn(saved ?? {}, "medium")).toBe(Object.hasOwn(link, "medium"));
      expect(Object.hasOwn(saved ?? {}, "lengthM")).toBe(Object.hasOwn(link, "lengthM"));
      expect(Object.is(saved?.lengthM, -0)).toBe(false);
    }
    for (const [index, region] of regions.entries()) {
      expect(board.parts.find((node) => node.id === `part${index}`)?.props.region).toBe(region);
      expect(board.zones.find((node) => node.id === `region${index}`)?.props.region).toBe(region);
    }
    const canonical = JSON.parse(await page.evaluate(() => window.physicsFixture.canonical()));
    expect(canonical).toEqual(board);
    await page.screenshot({
      path: testInfo.outputPath(`physical-document-${theme}.png`),
      fullPage: true,
    });
  });
}

test("invalid physical fields leave the open and saved board intact", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto(origin.url);
  await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
  const valid = validFile();
  await importFile(page, valid);
  await saveAndReload(page);
  const before = await page.evaluate(() => window.physicsFixture.canonical());
  const invalidFields = {
    medium: [null, "glass", "SMF", " smf", 1, false, [], {}],
    lengthM: [
      null,
      -1,
      -0.000001,
      1_000_000_001,
      0.0000001,
      0.0000005,
      1.2345678,
      "1",
      false,
      [],
      {},
    ],
  };
  for (const [field, invalid] of Object.entries(invalidFields)) {
    for (const item of invalid) {
      const value = structuredClone(valid);
      Object.assign(value.snapshot.links.wire ?? {}, { [field]: item });
      await importFile(page, value, /medium|length/i);
      expect(await page.evaluate(() => window.physicsFixture.canonical())).toBe(before);
    }
  }
  for (const id of ["a", "region"]) {
    for (const region of [null, "eu", "EU-WEST", "eu-west ", 1, false, [], ["eu-west"], {}]) {
      const value = structuredClone(valid);
      const node = value.snapshot.nodes[id];
      if (!node) throw Error("The region node is missing.");
      node.props.region = region;
      await importFile(page, value, /region/i);
      expect(await page.evaluate(() => window.physicsFixture.canonical())).toBe(before);
    }
  }
  expect(await exportBoard(page)).toEqual(valid);
  await saveAndReload(page);
  expect(await exportBoard(page)).toEqual(valid);
});
