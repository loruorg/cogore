import { readFileSync } from "node:fs";
import type { BuiltLevel, CorePack, LevelText, LocalePack } from "@cogore/schema";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, expect, test, vi } from "vitest";
import LevelMap from "../features/map/LevelMap";
import { corePath } from "./core-path";
import { readLevelMap } from "./map-content";
import { worlds } from "./worlds";

const readers = vi.hoisted(() => ({ ordinary: vi.fn(), path: vi.fn() }));
vi.mock("./content", () => ({ readContent: readers.ordinary }));
vi.mock("./path-content", () => ({ readPathContent: readers.path }));
const ids = ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] as const;
const json = (file: string) => JSON.parse(readFileSync(file, "utf8"));
function row(id: string) {
  const file = `levels/${id.split("-")[0]}/${id}.json`;
  return {
    level: { spec: json(`packages/content/${file}`) } as BuiltLevel,
    words: json(`packages/content/text/en/${file}`) as LevelText,
  };
}
function setup() {
  const first = row("signal-01");
  const core: Pick<CorePack, "levels"> = { levels: { "signal-01": first.level } };
  const text: Pick<LocalePack, "levels"> = { levels: { "signal-01": first.words } };
  const paths = ids.map(row);
  readers.ordinary.mockReturnValue({ core, text });
  readers.path.mockReturnValue(paths);
  return { core, text, paths, first };
}
beforeEach(() => vi.resetAllMocks());

test("map includes main and all five checked Path rows without merging their resources", () => {
  const input = setup();
  const before = structuredClone(input);
  const levels = readLevelMap();
  expect(readers.path).toHaveBeenCalledExactlyOnceWith(input.core);
  expect(levels.map((level) => level.id)).toEqual(["signal-01", ...ids]);
  expect(levels.map((level) => level.title)).toEqual([
    input.first.words.title,
    ...input.paths.map((path) => path.words.title),
  ]);
  expect(levels.map((level) => level.world)).toEqual([
    "signal",
    "metal",
    "fabric",
    "light",
    "light",
    "light",
  ]);
  expect(input).toEqual(before);
  expect(Object.keys(input.core.levels)).toEqual(["signal-01"]);
  for (const level of levels) {
    // Navigation data only. The span is there when the level names one.
    expect(
      Object.keys(level)
        .filter((key) => key !== "span")
        .sort(),
    ).toEqual(["brief", "concepts", "difficulty", "id", "order", "title", "type", "world"]);
    if ("span" in level) expect(typeof level.span).toBe("string");
  }
});

test("server-rendered map opens the first core level, shows open worlds and hides locked ones", () => {
  setup();
  const depth = (id: string, world: string, order: number) => ({
    id,
    title: id,
    world,
    order,
    type: "build",
    difficulty: 2,
    concepts: [],
    brief: "",
  });
  // Two depth levels: Signal opens in chapter 1, Light only in chapter 8.
  const levels = [
    ...readLevelMap(),
    depth("signal-06", "signal", 6),
    depth("light-09", "light", 9),
  ];
  const chapters = corePath(new Set(levels.map((level) => level.id)));
  const html = renderToStaticMarkup(
    createElement(LevelMap, {
      levels,
      chapters,
      worlds: worlds.filter((world) => levels.some((level) => level.world === world.id)),
    }),
  );
  // One clear next step: the Continue card points at the first core level.
  expect(html).toContain("Start here");
  expect(html).toMatch(/class="btn btn-primary map-continue-play" href="\/play\/signal-01"/);
  expect(html.match(/data-state="next"/g)).toHaveLength(1);
  // Every level has exactly one anchored row, so a back link finds it.
  for (const level of levels)
    expect(html.match(new RegExp(`data-level="${level.id}"`, "g")), level.id).toHaveLength(1);
  // A new player sees the worlds of the first chapter. Later worlds stay hidden.
  expect(html).toMatch(/<li id="signal" class="map-world" data-state="open">/);
  expect(html).toMatch(/<li id="light" class="map-world" hidden="" data-state="locked">/);
  // Without a script the map has no Daily link unless the build has the Daily page.
  expect(html).not.toContain('href="/daily"');
});

test("no Path index preserves ordinary rows and the existing title fallback", () => {
  const input = setup();
  readers.path.mockReturnValue([]);
  delete input.text.levels["signal-01"];
  expect(readLevelMap()).toEqual([
    {
      id: "signal-01",
      title: "signal-01",
      world: "signal",
      order: input.first.level.spec.order,
      type: input.first.level.spec.type,
      difficulty: input.first.level.spec.difficulty,
      concepts: input.first.level.spec.concepts,
      brief: "",
    },
  ]);
});

test("a rejected Path index stops map generation instead of hiding bad rows", () => {
  setup();
  readers.path.mockImplementation(() => {
    throw new Error("Path content: duplicate level ID");
  });
  expect(() => readLevelMap()).toThrow("Path content: duplicate level ID");
});
