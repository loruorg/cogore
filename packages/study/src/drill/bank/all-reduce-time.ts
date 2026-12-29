import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const allReduceTime: Drill = {
  id: "all-reduce-time",
  title: "Time of a ring all-reduce",
  track: "distributed",
  lessons: ["ring-and-tree-all-reduce", "collectives"],
  generate(seed) {
    const random = seeded(seed);
    const ranks = random.pick([8, 16, 32, 64, 128]);
    const size = random.pick([0.5, 1, 2, 4, 14, 16]);
    const bandwidth = random.pick([25, 50, 100, 400]);
    const latency = random.pick([2, 5, 10]);
    const moved = (2 * (ranks - 1) * size) / ranks;
    const transfer = (moved / bandwidth) * 1000;
    const waiting = (2 * (ranks - 1) * latency) / 1000;
    const answer = transfer + waiting;
    return {
      prompt:
        "The ranks sum one buffer with a ring all-reduce. Bandwidth is per rank and direction. How long does it take?",
      given: [
        given("Ranks", ranks),
        given("Buffer", size, "GB"),
        given("Bandwidth", bandwidth, "GB/s"),
        given("Latency per step", latency, "µs"),
      ],
      answer,
      unit: "ms",
      tolerance: 0.1,
      steps: [
        `Each rank sends 2 × (${ranks} - 1) / ${ranks} × ${size} GB = ${amount(moved, "GB")}.`,
        `Transfer: ${num(moved)} / ${bandwidth} = ${amount(transfer, "ms")}.`,
        `Latency: 2 × ${ranks - 1} steps × ${latency} µs = ${amount(waiting, "ms")}.`,
        `Together: ${amount(answer, "ms")}.`,
      ],
      anchor:
        "For a large buffer the time is twice the buffer over the bandwidth, and the number of ranks almost does not matter.",
    };
  },
};
