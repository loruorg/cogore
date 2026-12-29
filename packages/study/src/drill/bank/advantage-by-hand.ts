import { type Drill, drawUntil, given } from "../drill.ts";
import { num } from "../number.ts";
import { seeded } from "../random.ts";

const signed = (value: number) => (value < 0 ? `(${num(value)})` : num(value));

export const advantageByHand: Drill = {
  id: "advantage-by-hand",
  title: "Generalized advantage by hand",
  track: "rl",
  lessons: ["advantages-and-baselines", "temporal-difference-learning"],
  generate(seed) {
    return drawUntil(
      seeded(seed),
      (random) => {
        const discount = random.pick([0.9, 0.95, 1]);
        const mix = random.pick([0.5, 0.8, 0.9]);
        const first = random.pick([0, 0, 1]);
        const second = random.pick([0, 0, 1]);
        const last = random.pick([0, 1, 1, 2]);
        const values = [0, 1, 2].map(() => random.range(0.1, 0.9, 0.1)) as [number, number, number];
        const errors = [
          first + discount * values[1] - values[0],
          second + discount * values[2] - values[1],
          last - values[2],
        ] as [number, number, number];
        const fade = discount * mix;
        const answer = errors[0] + fade * errors[1] + fade ** 2 * errors[2];
        return {
          prompt:
            "An episode has three steps and then ends. Compute the generalized advantage of the first step.",
          given: [
            given("Reward 1", first),
            given("Reward 2", second),
            given("Reward 3", last),
            given("Value 1", values[0]),
            given("Value 2", values[1]),
            given("Value 3", values[2]),
            given("Discount", discount),
            given("Lambda", mix),
          ],
          answer,
          unit: "",
          tolerance: 0.03,
          steps: [
            `Error 1: ${first} + ${discount} × ${values[1]} - ${values[0]} = ${num(errors[0])}.`,
            `Error 2: ${second} + ${discount} × ${values[2]} - ${values[1]} = ${num(errors[1])}.`,
            `Error 3: ${last} + 0 - ${values[2]} = ${num(errors[2])}. The value after the end is 0.`,
            `Weight per step: ${discount} × ${mix} = ${num(fade)}, then ${num(fade ** 2)}.`,
            `Sum: ${num(errors[0])} + ${num(fade)} × ${signed(errors[1])} + ${num(fade ** 2)} × ${signed(errors[2])} = ${num(answer)}.`,
          ],
          anchor:
            "Work from the back: advantage = error + weight × next advantage. That takes one multiplication for each step.",
        };
      },
      0.3,
      4,
    );
  },
};
