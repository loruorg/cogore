import type { PartGauge, PartSpec } from "@cogore/schema";
import { expect, it } from "vitest";
import database from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { type DisplayOptions, scenePrimitives } from "./scene";
import { SceneCache } from "./scene-cache";
import { cssBoardColors } from "./svg";

it("retains unrelated geometry while edits, previews, selection, gauges, routes and themes match a fresh scene", () => {
  const model = new BoardModel(
    createDocument(),
    new Map([api, database].map((part) => [part.id, part as PartSpec])),
  );
  const a = model.addPart(api.id, { x: 0, y: 0 }),
    b = model.addPart(database.id, { x: 400, y: 0 });
  const link = model.connect(a, b);
  const cache = new SceneCache();
  let options: DisplayOptions = { colors: cssBoardColors, zoom: 1 };
  const initial = scenePrimitives(model, options, cache);
  const unchanged = scenePrimitives(model, options, cache);
  expect(unchanged).toEqual(initial);
  expect(unchanged.every((item, index) => item === initial[index])).toBe(true);
  const body = initial.find((item) => item.kind === "path" && item.nodeId === b);
  options = { ...options, preview: { ids: new Set([a]), dx: 20, dy: 40 } };
  const preview = scenePrimitives(model, options, cache);
  expect(preview).toEqual(scenePrimitives(model, options));
  expect(preview.find((item) => item.kind === "path" && item.nodeId === b)).toBe(body);
  const verify = () =>
    expect(scenePrimitives(model, options, cache)).toEqual(scenePrimitives(model, options));
  model.select([b]);
  verify();
  options = {
    colors: options.colors,
    zoom: 1,
    metrics: new Map([[a, { cpu: 255, state: "failed" } as PartGauge]]),
  };
  verify();
  model.move([a], 80, 0);
  verify();
  model.rename(a, "Orders");
  verify();
  model.scene.routes.set(link, [
    { x: 224, y: 40 },
    { x: 320, y: -80 },
    { x: 400, y: 40 },
  ]);
  verify();
  options = { ...options, zoom: 0.3 };
  verify();
  options = { ...options, colors: { ...options.colors, chip: "#123456" }, labelSize: 18, zoom: 1 };
  verify();
  model.delete([b]);
  verify();
  model.destroy();
});
