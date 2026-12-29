import { type Learner, makeGraph, trials } from "./simulate.ts";

/** Measures the skip test: node measure.ts <trials> <lessons> [learner]. Run learners in parallel. */
const [count = "40", size = "60", only] = process.argv.slice(2);
const learners: Learner[] = [
  "novice",
  "uneven expert",
  "full expert",
  "random guesser",
  "careless expert",
];
for (const who of learners.filter((name) => !only || name.startsWith(only))) {
  const start = performance.now();
  const result = trials(Number(count), who, (seed) => makeGraph(Number(size), seed));
  const percent = (value: number) => `${(value * 100).toFixed(1)}%`.padStart(6);
  console.log(
    `${size.padStart(3)} lessons ${who.padEnd(15)} wrong ${percent(result.wrong)} missed ${percent(result.missed)} skipped ${percent(result.skipped)} questions ${result.asked.toFixed(1)} (${result.shortest} to ${result.longest}), ${((performance.now() - start) / Number(count) / result.asked).toFixed(0)} ms each`,
  );
}
