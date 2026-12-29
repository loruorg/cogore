import { expect, it } from "vitest";
import { notes, pitch, type SoundName, sound } from "./sound";

const names: SoundName[] = [
  "tap",
  "pick",
  "right",
  "wrong",
  "finish",
  "perfect",
  "level",
  "streak",
  "chest",
  "count",
  "land",
  "connect",
  "cut",
  "run",
  "hot",
  "pass",
];
it("every note is on the scale, in a range that a phone speaker can play", () => {
  for (const name of names)
    for (const combo of [1, 4, 99])
      for (const note of notes(name, combo)) {
        expect(pitch(note.step)).toBeGreaterThan(140);
        expect(pitch(note.step)).toBeLessThan(2400);
        expect((note.at ?? 0) + (note.length ?? 0.3)).toBeLessThan(2);
      }
});
it("a row of right answers climbs and then stays", () => {
  const first = (combo: number) => pitch(notes("right", combo)[0]?.step ?? 0);
  expect(first(2)).toBeGreaterThan(first(1));
  expect(first(8)).toBeGreaterThan(first(7));
  expect(first(20)).toBe(first(8));
});
it("is silent with no page and with no audio device", () => {
  expect(sound("tap")).toBe(false);
});
