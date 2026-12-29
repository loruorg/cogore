import { BoardModel, createDocument, roots } from "@cogore/board";
import type { PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import client from "../../../../../packages/content/catalog/parts/client.web.json";
import api from "../../../../../packages/content/catalog/parts/svc.api.fast.json";
import { defaultSettings, parseSettings, type SandboxSettings, savedSettings } from "./settings";

function board() {
  const model = new BoardModel(
    createDocument(),
    new Map([client, api].map((part) => [part.id, part as PartSpec])),
  );
  model.addPart(client.id, { x: 0, y: 0 });
  return model;
}

function first(settings: SandboxSettings) {
  const traffic = settings.traffic.classes[0];
  if (!traffic) throw new Error("The default traffic class is missing.");
  return traffic;
}

describe("sandbox imported settings", () => {
  it("keeps the largest seed exact and preserves a fixed destination", () => {
    const model = board();
    const sink = model.addPart(api.id, { x: 200, y: 0 });
    const settings = defaultSettings(model);
    settings.seed = "18446744073709551615";
    first(settings).destinations = [sink];
    expect(parseSettings(settings, model)).toEqual(settings);
    settings.seed = "18446744073709551616";
    expect(() => parseSettings(settings, model)).toThrow("Seed: check the value");
    model.destroy();
  });
  it("lets the player repair a deleted source but stops it before a run", () => {
    const model = board();
    const settings = defaultSettings(model);
    roots(model.doc).meta.set("sandbox", settings);
    model.delete([first(settings).from]);
    expect(savedSettings(model).traffic).toEqual(settings.traffic);
    expect(() => parseSettings(savedSettings(model), model)).toThrow("Select a client");
    model.destroy();
  });
  it("rejects future versions and broken numeric data without overwriting them", () => {
    const model = board();
    const settings = { ...defaultSettings(model), version: 2 };
    roots(model.doc).meta.set("sandbox", settings);
    expect(() => savedSettings(model)).toThrow("newer app");
    expect(roots(model.doc).meta.get("sandbox")).toEqual(settings);
    expect(() =>
      parseSettings({ ...settings, version: 1, time: { ticks: 864001, tickSeconds: 0.1 } }, model),
    ).toThrow("Test length: check the value");
    expect(() =>
      parseSettings(
        { ...settings, version: 1, limits: { ...settings.limits, maxParts: -1 } },
        model,
      ),
    ).toThrow("Maximum parts: check the value");
    model.destroy();
  });
  it("rejects unknown imported regions and source or duplicate destinations", () => {
    const model = board();
    const settings = defaultSettings(model);
    for (const regions of [[""], [" eu-central "], ["unknown"], ["eu-central", "unknown"]]) {
      const raw = { ...settings, limits: { ...settings.limits, regions } };
      expect(() => parseSettings(raw, model)).toThrow("Allowed regions: check the value");
      expect(raw.limits.regions).toEqual(regions);
    }
    settings.limits.regions = ["eu-central"];
    expect(parseSettings(settings, model).limits.regions).toEqual(["eu-central"]);
    first(settings).destinations = [first(settings).from];
    expect(() => parseSettings(settings, model)).toThrow("destination");
    const sink = model.addPart(api.id, { x: 200, y: 0 });
    first(settings).destinations = [sink, sink];
    expect(() => parseSettings(settings, model)).toThrow();
    model.destroy();
  });
});
