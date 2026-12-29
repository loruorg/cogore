import { type Drill, drawUntil, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const bandMatchProbability: Drill = {
  id: "band-match-probability",
  title: "Chance to catch a near-duplicate",
  track: "data",
  lessons: ["exact-and-near-duplicates"],
  generate(seed) {
    return drawUntil(
      seeded(seed),
      (random) => {
        const similarity = random.range(0.5, 0.95, 0.05);
        const rows = random.pick([4, 5, 8, 10]);
        const bands = random.pick([10, 16, 20, 25, 50]);
        const band = similarity ** rows;
        const answer = 100 * (1 - (1 - band) ** bands);
        return {
          prompt:
            "MinHash signatures are cut into bands. Two documents become a candidate pair when at least one band matches in every row. What is the probability for this pair?",
          given: [
            given("Similarity", similarity),
            given("Bands", bands),
            given("Rows per band", rows),
          ],
          answer,
          unit: "%",
          tolerance: 0.05,
          steps: [
            `One band matches with ${similarity}^${rows} = ${num(band)}.`,
            `No band matches with (1 - ${num(band)})^${bands} = ${num((1 - band) ** bands)}.`,
            `At least one matches with 1 - ${num((1 - band) ** bands)} = ${amount(answer, "%")}.`,
          ],
          anchor:
            "The curve turns near (1 / bands)^(1 / rows). For 20 bands of 5 rows that is a similarity of 0.55.",
        };
      },
      3,
      99.5,
    );
  },
};
