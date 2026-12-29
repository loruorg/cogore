import type { PartSpec } from "@cogore/schema";
import { expect, it } from "vitest";
import database from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { linkPorts } from "./ports";

it("reuses port order until a document edit and updates both endpoints after move and undo", () => {
  const model = new BoardModel(
    createDocument(),
    new Map([api, database].map((part) => [part.id, part as PartSpec])),
  );
  const a = model.addPart("svc.api.fast", { x: 0, y: 0 });
  const b = model.addPart("db.postgres", { x: 400, y: 0 });
  const link = model.connect(a, b);
  const original = linkPorts(model.scene, link);
  expect(original).not.toBeNull();
  expect(linkPorts(model.scene, link)).toBe(original);
  model.move([b], 80, 0);
  const moved = linkPorts(model.scene, link);
  expect(moved).not.toBe(original);
  expect(moved?.to.x).toBe((original?.to.x ?? 0) + 80);
  expect(linkPorts(model.scene, link)).toBe(moved);
  model.undo();
  expect(linkPorts(model.scene, link)).toEqual(original);
  model.select([link]);
  model.delete([link]);
  expect(linkPorts(model.scene, link)).toBeNull();
  model.destroy();
});
