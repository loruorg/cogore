import { existsSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import example from "./example.json";
import {
  budget,
  decode,
  defaults,
  encode,
  fields,
  knobs,
  lessons,
  plan,
  presets,
  type RecordRun,
  scoreText,
  stepShare,
  suggestion,
} from "./game";
import { best, remember } from "./history";
import { vocabulary } from "./vocabulary";

describe("training budget", () => {
  it("matches the measured default and spends only whole updates", () => {
    expect(plan(defaults)).toMatchObject({ parameters: 21504, steps: 7443, tokens: 1905408 });
    for (const width of knobs.width)
      for (const layers of knobs.layers)
        for (const context of knobs.context)
          for (const batch of knobs.batch) {
            const { steps, cost } = plan({ ...defaults, width, layers, context, batch });
            expect(steps * cost).toBeLessThanOrEqual(budget);
            expect((steps + 1) * cost).toBeGreaterThan(budget);
          }
    expect(plan({ ...defaults, width: 128, layers: 4, context: 64, batch: 16 }).steps).toBe(63);
    expect(suggestion({ ...defaults, rate: 0.35 }, 2).next.rate).toBe(0.008);
  });
  it("links each setting to a lesson", () => {
    for (const id of Object.values(lessons))
      expect(
        ["architecture", "pretraining"].some((track) =>
          existsSync(join("packages/content/study/lessons", track, `${id}.yaml`)),
        ),
      ).toBe(true);
  });
});
describe("replay code", () => {
  it("restores every choice and the exact float even at the largest seed", () => {
    for (const key of fields)
      for (const v of knobs[key]) {
        const run = { config: { ...defaults, [key]: v, seed: 4294967295 }, score: example.score };
        expect(encode(run)).toMatch(/^[\w-]{16}$/u);
        expect(decode(encode(run))).toEqual(run);
      }
    expect(scoreText(example.score)).toBe("1.485");
  });
  it("ignores malformed, future, unbounded and nonfinite runs", () => {
    for (const code of [
      "",
      null,
      "x",
      "AAAAAAAAAAAAAAAA",
      "________________",
      "<script>",
      "AQD_____AAAAAAAA",
      encode({ config: defaults, score: NaN }),
      encode({ config: { ...defaults, seed: 0 }, score: 2 }),
    ])
      expect(decode(code)).toBeUndefined();
  });
  it("keeps the best of six scores and deduplicates replays", () => {
    let runs: RecordRun[] = [];
    for (let i = 0; i < 10; i++) {
      const run: RecordRun = {
        config: { ...defaults, seed: i + 1 },
        score: 1 + i / 10,
        curve: [[1, 1]],
        sample: "abc",
      };
      runs = remember(run, remember(run, runs));
    }
    expect(runs).toHaveLength(6);
    expect(best(runs)?.score).toBe(1);
    expect(runs[0]?.score).toBe(1.9);
    expect(presets).toHaveLength(3);
  });
});

describe("what Jay writes", () => {
  it("counts different complete words from the training split and marks each occurrence", () => {
    const watch = vocabulary("read or write can't re-read the line.\nnever seen");
    const sample = watch("read read re-read never. read");
    expect(sample.count).toBe(2);
    expect(sample.matches.map(([start, end]) => sample.text.slice(start, end))).toEqual([
      "read",
      "read",
      "re-read",
    ]);
    expect(watch("line or read.", "a").count).toBe(3);
    expect(watch("can't write. seen ").count).toBe(5);
    expect(watch("line.").count).toBe(6);
    expect(vocabulary("read.")("read").count).toBe(0);
  });
  it("trades steps for width and proposes exactly one valid change", () => {
    let share = 0;
    for (const width of knobs.width) {
      const fraction = stepShare(plan({ ...defaults, width }).cost);
      expect(fraction).toBeGreaterThan(share);
      expect(fraction).toBeLessThan(1);
      share = fraction;
    }
    for (const key of fields)
      for (const v of knobs[key])
        for (const score of [1.4, 1.6]) {
          const c = { ...defaults, [key]: v, seed: 4294967295 };
          const { next } = suggestion(c, score);
          const choices = [...fields, "seed" as const];
          expect(choices.filter((k) => next[k] !== c[k])).toHaveLength(1);
          expect(decode(encode({ config: next, score }))?.config).toEqual(next);
        }
    expect(suggestion({ ...defaults, width: 128 }, 2).next.width).toBe(64);
  });
});

it("compares losses at the same share of the training budget", async () => {
  const { referenceLoss } = await import("./graph");
  expect(referenceLoss([], 0.5)).toBeUndefined();
  expect(
    referenceLoss(
      [
        [0.25, 4],
        [0.75, 2],
      ],
      0.5,
    ),
  ).toBe(3);
  expect(
    referenceLoss(
      [
        [0.25, 4],
        [0.75, 2],
      ],
      1,
    ),
  ).toBe(2);
});
