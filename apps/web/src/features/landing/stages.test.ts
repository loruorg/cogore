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
