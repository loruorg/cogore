import type { PartSpec } from "@cogore/schema";
import { expect, it } from "vitest";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument, simulationSnapshot } from "../doc/document";
import { BoardModel } from "./board";

it("rejects a zero boot time but permits the autoscale controls", () => {
  const model = new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));
  const id = model.addPart(api.id, { x: 0, y: 0 });
  expect(simulationSnapshot(model.doc).parts[0]?.props.bootS).toBe(90);
  expect(() => model.setProperty([id], "bootS", 0)).toThrow("Invalid part setting.");
  expect(simulationSnapshot(model.doc).parts[0]?.props.bootS).toBe(90);
  for (const [key, value] of [
    ["minReplicas", 3],
    ["maxReplicas", 8],
    ["targetUtilization", 0.6],
    ["cooldownS", 60],
  ] as const) {
    model.setProperty([id], key, value);
    expect(simulationSnapshot(model.doc).parts[0]?.props[key]).toBe(value);
  }
  model.destroy();
});
