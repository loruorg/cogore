import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import example from "./example.json";
import { defaults, type Point, plan } from "./game";
import { referenceLoss } from "./graph";
import { progressAt } from "./replay";
import { vocabulary } from "./vocabulary";

describe("the recording of the default run", () => {
  const { frames } = example;
  const { steps } = plan(defaults);

  it("has texts of the run, at the steps where the trainer writes one", () => {
    const interval = Math.ceil(steps / 48);
    for (const { step } of frames)
      expect(
        step === Math.ceil(interval / 3) || step % interval === 0 || step === steps,
        String(step),
      ).toBe(true);
    expect(`the ${frames.at(-1)?.text}`).toBe(example.sample);
  });

  it("marks and counts the words as the live run does", () => {
    const corpus = readFileSync("packages/study/train-text.txt", "utf8");
    const written = vocabulary(corpus);
    let words = 0;
    expect(written(example.initial).count).toBe(0);
    for (const { text, matches, count } of frames) {
      const sample = written(text);
      expect(matches).toEqual(sample.matches);
      // The run also counts the words of the texts between these frames.
      expect(count).toBeGreaterThanOrEqual(Math.max(words, sample.count));
      words = count;
    }
  });

  it("agrees with the recorded curve", () => {
    for (const { step, loss } of frames.slice(1))
      expect(
        Math.abs(loss - (referenceLoss(example.curve as Point[], step / steps) ?? 0)),
      ).toBeLessThan(0.05);
  });

  it("starts at the untrained model and ends with the whole budget", () => {
    expect(progressAt(0)).toBe(0);
    expect(progressAt(8000)).toBe(1);
  });
});
