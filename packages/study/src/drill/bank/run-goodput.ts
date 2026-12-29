import { type Drill, drawUntil, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const runGoodput: Drill = {
  id: "run-goodput",
  title: "Goodput with failures",
  track: "cluster",
  lessons: ["goodput-and-failure-math", "elastic-and-fault-tolerant-training"],
  generate(seed) {
    return drawUntil(
      seeded(seed),
      (random) => {
        const save = random.pick([0.5, 1, 2, 4]);
        const interval = random.pick([15, 20, 30, 45, 60]);
        const restart = random.pick([5, 10, 15, 20, 30]);
        const between = random.pick([3, 4, 6, 8, 12, 24]);
        const saving = save / interval;
        const failing = (interval / 2 + restart) / (between * 60);
        const answer = 100 * (1 - saving - failing);
        return {
          prompt:
            "A save stops the run, and a failure loses half an interval on average plus the restart. What share of the time makes progress? Add the two losses.",
          given: [
            given("Time of one save", save, "min"),
            given("Time between saves", interval, "min"),
            given("Restart", restart, "min"),
            given("Mean time between failures", between, "h"),
          ],
          answer,
          unit: "%",
          tolerance: 0.02,
          steps: [
            `Saves: ${save} / ${interval} = ${amount(100 * saving, "%")}.`,
            `One failure costs ${interval} / 2 + ${restart} = ${amount(interval / 2 + restart, "min")}.`,
            `Failures: ${num(interval / 2 + restart)} / (${between} × 60) = ${amount(100 * failing, "%")}.`,
            `Goodput: 100 - ${num(100 * saving)} - ${num(100 * failing)} = ${amount(answer, "%")}.`,
          ],
          anchor:
            "Compute the two losses, never the whole. Then compare them: when the restart is longer than half an interval, saving more often helps little.",
        };
      },
      55,
      99,
    );
  },
};
