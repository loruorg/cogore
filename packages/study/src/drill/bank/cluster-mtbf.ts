import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const clusterMtbf: Drill = {
  id: "cluster-mtbf",
  title: "Time between failures of a cluster",
  track: "cluster",
  lessons: ["goodput-and-failure-math", "node-health-and-burn-in"],
  generate(seed) {
    const random = seeded(seed);
    const gpus = random.pick([1024, 2048, 4096, 8192, 16_384, 32_768]);
    const perNode = random.pick([4, 8]);
    const node = random.pick([10_000, 20_000, 30_000, 50_000]);
    const nodes = gpus / perNode;
    const answer = node / nodes;
    return {
      prompt:
        "One failed node stops the whole job. Failures are independent. What is the mean time between failures of the job?",
      given: [
        given("GPUs", gpus),
        given("GPUs per node", perNode),
        given("Mean time between failures of a node", node, "h"),
      ],
      answer,
      unit: "h",
      tolerance: 0.1,
      steps: [
        `Nodes: ${num(gpus)} / ${perNode} = ${num(nodes)}.`,
        `Failure rates add, so divide the time by the nodes: ${num(node)} / ${num(nodes)} = ${amount(answer, "h")}.`,
      ],
      anchor:
        "A year has 8,760 hours. With 1,000 nodes that each fail once in a year, the job stops about every 9 hours.",
    };
  },
};
