import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const epochsPerSource: Drill = {
  id: "epochs-per-source",
  title: "Epochs of one data source",
  track: "data",
  lessons: ["data-mixtures", "semantic-dedup-and-selection"],
  generate(seed) {
    const random = seeded(seed);
    const run = random.pick([2e12, 5e12, 10e12, 15e12]);
    const weight = random.pick([1, 2, 3, 5, 8, 10]);
    const source = random.pick([20e9, 40e9, 60e9, 100e9, 250e9]);
    const taken = (run * weight) / 100;
    const answer = taken / source;
    return {
      prompt:
        "The mixture draws a fixed share of the training tokens from one source. How many times does the run read that source?",
      given: [
        given("Training tokens", run),
        given("Share of the mixture", weight, "%"),
        given("Tokens in the source", source),
      ],
      answer,
      unit: "epochs",
      tolerance: 0.05,
      steps: [
        `Tokens drawn: ${num(run)} × ${weight / 100} = ${num(taken)}.`,
        `Epochs: ${num(taken)} / ${num(source)} = ${amount(answer, "epochs")}.`,
      ],
      anchor:
        "One percent of a 10 trillion token run is 100 billion tokens. Compare that with the size of the source.",
    };
  },
};
