import { expect, type Page, test } from "@playwright/test";
import type { BoardFile } from "../../packages/board/src/doc/schema";
import { boardFile, exportBoard } from "./support/a2-board-file";

function fixture(): BoardFile {
  const kinds = ["region", "az", "vpc", "host", "die", "core", "numa", "datacenter", "row", "rack"];
  const nodes: BoardFile["snapshot"]["nodes"] = {};
  kinds.forEach((kind, index) => {
    nodes[kind] = {
      kind: "zone",
      type: `zone.${kind}`,
      x: index * 20,
      y: index * 20,
      w: 800 - index * 50,
      h: 600 - index * 35,
      parent: index ? (kinds[index - 1] ?? null) : null,
      props: {},
      locked: false,
      label: kind,
      z: String(index),
      v: 1,
    };
  });
  for (const id of ["feed-a", "feed-b"])
    nodes[id] = {
      kind: "zone",
      type: "zone.power",
      x: 0,
      y: 0,
      w: 800,
      h: 600,
      parent: "datacenter",
      props: { feeds: ["rack"] },
      locked: false,
      label: id,
      z: "11",
      v: 1,
    };
  nodes.city = {
    kind: "part",
    type: "client.web",
    x: 240,
    y: 240,
    parent: "rack",
    props: { lat: 51.5074, lon: -0.1278 },
    locked: false,
    label: "City",
    z: "12",
    v: 1,
  };
  return {
    schema: 1,
    catalogVersion: "1",
    snapshot: {
      meta: {
        schema: 1,
        catalogVersion: "1",
        priceTable: "2026-10",
        title: "Placement test",
        seed: "1",
        levelId: null,
        stageId: null,
        createdAt: "2026-10-04T00:00:00Z",
        routing: "trace",
        map: { projection: "equirectangular" },
      },
      nodes,
      links: {},
    },
  };
}

async function importFile(page: Page, file: BoardFile) {
  await page.getByLabel("Import board file").setInputFiles({
    name: "placement.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
}

function node(file: BoardFile, id: string) {
  const value = file.snapshot.nodes[id];
  if (!value) throw new Error(`Missing fixture node: ${id}`);
  return value;
}

test("placement, map and both rack feeds survive import, save and browser reload", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/sandbox");
  await expect(page.getByRole("application")).toBeVisible();
  const source = fixture();
  await importFile(page, source);
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board imported.");
  const before = await exportBoard(page);
  expect(before.snapshot.meta.map).toEqual(source.snapshot.meta.map);
  expect(before.snapshot.nodes).toEqual(source.snapshot.nodes);
  await boardFile(page, "Save");
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
  await page.reload();
  await expect(page.getByRole("application")).toBeVisible();
  expect(await exportBoard(page)).toEqual(before);
  expect(errors).toEqual([]);
});

test("invalid physical data cannot replace the saved board", async ({ page }) => {
  await page.goto("/sandbox");
  await expect(page.getByRole("application")).toBeVisible();
  await importFile(page, fixture());
  const status = page.getByRole("status", { name: "Board status" });
  await expect(status).toHaveText("Board imported.");
  const before = await exportBoard(page);
  const invalid: Array<[BoardFile, RegExp]> = [];
  const map = fixture();
  map.snapshot.meta.map = { projection: "mercator" } as never;
  invalid.push([map, /projection/i]);
  const dangling = fixture();
  node(dangling, "feed-a").props.feeds = ["missing-rack"];
  invalid.push([dangling, /feeds/i]);
  const parent = fixture();
  node(parent, "rack").parent = "feed-a";
  invalid.push([parent, /contain/i]);
  const coordinates = fixture();
  node(coordinates, "city").props.lat = 90.0000001;
  invalid.push([coordinates, /coordinate|latitude|pair/i]);
  for (const [file, message] of invalid) {
    await importFile(page, file);
    await expect(status).toHaveText(message);
    expect(await exportBoard(page)).toEqual(before);
  }
  await boardFile(page, "Save");
  await expect(status).toHaveText("Board saved.");
  await page.reload();
  await expect(page.getByRole("application")).toBeVisible();
  expect(await exportBoard(page)).toEqual(before);
});
