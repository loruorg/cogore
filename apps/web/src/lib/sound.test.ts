import { describe, expect, it } from "vitest";
import { sound } from "./sound";
import { type SoundName, score, sliderSteps, soundNames, variant } from "./sound/score";
import { loudness, pitch, render } from "./sound/synth";

const rate = 48_000;
/** Every sound in each form that a page can play. */
const forms = soundNames.flatMap((name) => {
  const count = { right: 8, pass: 3, step: sliderSteps, flow: 3 }[name as string] ?? 1;
  const from = name === "right" || name === "pass" ? 1 : 0;
  return Array.from({ length: count }, (_, index) => ({ name, kind: from + index }));
});
const made = new Map(
  forms.map(({ name, kind }) => [`${name} ${kind}`, render(score(name, kind), rate)] as const),
);

describe("the sounds", () => {
  it.each(forms)("$name $kind is loud enough on a small speaker and does not crack", (form) => {
    const { left, right } = made.get(`${form.name} ${form.kind}`) ?? { left: [], right: [] };
    const sides = [Float32Array.from(left), Float32Array.from(right)];
    const peak = sides.flatMap((side) => [...side]).reduce((a, b) => Math.max(a, Math.abs(b)), 0);
    expect(peak).toBeLessThan(0.96);
    expect(loudness(sides, rate)).toBeGreaterThan(score(form.name, form.kind).level - 1.5);
    // It ends in silence, so it never clicks.
    for (const side of sides) expect(Math.abs(side.at(-1) ?? 1)).toBeLessThan(0.001);
  });
  it("uses quiet controls, clear answers and the loudest rewards", () => {
    const level = (name: SoundName) => score(name).level;
    for (const control of ["tap", "pick", "step", "open", "close"] as const)
      expect(level(control)).toBeLessThan(level("right") - 8);
    for (const reward of ["perfect", "pass", "level", "win"] as const)
      expect(level(reward)).toBeGreaterThan(level("right"));
    expect(level("wrong")).toBeLessThan(level("right"));
  });
  it("keeps a control short and a celebration under three seconds", () => {
    for (const name of ["tap", "press", "pick", "step", "on", "off", "lift"] as const)
      expect((made.get(`${name} 0`)?.left.length ?? rate) / rate).toBeLessThan(0.3);
    for (const { left } of made.values()) expect(left.length / rate).toBeLessThan(3);
  });
  it("stays on the scale, in a range that a phone can play", () => {
    for (const { name, kind } of forms)
      for (const note of score(name, kind).notes) {
        expect(pitch(note.step)).toBeGreaterThan(160);
        expect(pitch(note.step)).toBeLessThan(3600);
      }
  });
});

it("a row of right answers climbs and then stays", () => {
  const first = (combo: number) =>
    pitch(score("right", variant("right", { combo })).notes[0]?.step ?? 0);
  expect(first(2)).toBeGreaterThan(first(1));
  expect(first(8)).toBeGreaterThan(first(7));
  expect(first(20)).toBe(first(8));
});
it("a slider goes up from left to right", () => {
  const at = (value: number) =>
    pitch(score("step", variant("step", { value })).notes[0]?.step ?? 0);
  expect(at(0)).toBeLessThan(at(0.5));
  expect(at(0.5)).toBeLessThan(at(1));
  expect(at(9)).toBe(at(1));
});
it("a passed run plays one note for each star", () => {
  const bells = (stars: number) =>
    score("pass", stars).notes.filter((note) => note.voice === "glass" && (note.length ?? 0) < 1);
  expect(bells(1)).toHaveLength(1);
  expect(bells(3)).toHaveLength(3);
});
it("is silent with no page and with no audio device", () => {
  expect(sound("tap")).toBe(false);
});
