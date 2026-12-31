import { readStudy } from "@cogore/study/node";
import { expect, it } from "vitest";
import { stages } from "./stages";

it("every stage links to lessons that exist, once each", () => {
  const study = readStudy();
  const lessons = new Set(study.lessons.map(({ id }) => id));
  const tracks = new Set(study.tracks.map(({ id }) => id));
  const linked = stages.flatMap(({ topics }) => topics.map(([lesson]) => lesson));
  expect(linked.filter((id) => !lessons.has(id))).toEqual([]);
  expect(new Set(linked).size).toBe(linked.length);
  expect(stages.flatMap((stage) => stage.tracks).filter((id) => !tracks.has(id))).toEqual([]);
});

it.each(stages.map(({ id, picture }) => [id, picture] as const))(
  "the %s picture is small and moves only what the browser composes",
  (_, { art, keyframes, seconds }) => {
    expect(seconds).toBeGreaterThanOrEqual(4);
    expect(seconds).toBeLessThanOrEqual(6);
    expect(art.length + keyframes.length).toBeLessThan(20_000);
    // The theme owns the colors.
    expect(art + keyframes).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|NaN|undefined|Infinity/iu);
    const films = new Map(
      [...keyframes.matchAll(/@keyframes ([\w-]+)\{((?:[^{}]+\{[^{}]*\})+)\}/gu)].map(
        ([, name = "", steps = ""]) => [name, steps],
      ),
    );
    const used = [...art.matchAll(/--k:([\w-]+)/gu)].map(([, name = ""]) => name);
    expect(new Set(films.keys())).toEqual(new Set(used));
    for (const [name, steps] of films) {
      const places = [...steps.matchAll(/(?:^|[},])([\d.]+)%/gu)].map(([, at]) => Number(at));
      expect(places, name).toEqual([...new Set(places)].sort((a, b) => a - b));
      expect([places[0], places.at(-1)], name).toEqual([0, 100]);
      for (const [, property = ""] of steps.matchAll(/[{;]([a-z-]+):/gu))
        expect([
          "transform",
          "opacity",
          "stroke-dashoffset",
          "offset-distance",
          "animation-timing-function",
        ]).toContain(property);
    }
  },
);
