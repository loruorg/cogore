import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const clusterPower: Drill = {
  id: "cluster-power",
  title: "Power of a cluster",
  track: "cluster",
  lessons: ["power-and-cooling"],
  generate(seed) {
    const random = seeded(seed);
    const gpus = random.pick([1024, 4096, 8192, 16_384, 32_768, 100_000]);
    const chip = random.pick([700, 1000, 1200]);
    const rest = random.pick([30, 40, 50, 60]);
    const overhead = random.pick([1.1, 1.15, 1.2, 1.3, 1.4]);
    const each = chip * (1 + rest / 100);
    const answer = (gpus * each * overhead) / 1e6;
    return {
      prompt:
        "CPUs, memory, network and fans add a share on top of each GPU. The site multiplies the IT load by its PUE. How much power does the cluster draw?",
      given: [
        given("GPUs", gpus),
        given("Power per GPU", chip, "W"),
        given("Rest of the server", rest, "%"),
        given("PUE", overhead),
      ],
      answer,
      unit: "MW",
      tolerance: 0.1,
      steps: [
        `One GPU with its share of the server: ${num(chip)} × ${num(1 + rest / 100)} = ${amount(each, "W")}.`,
        `IT load: ${num(gpus)} × ${num(each)} W = ${amount((gpus * each) / 1e6, "MW")}.`,
        `At the site: × ${overhead} = ${amount(answer, "MW")}.`,
      ],
      anchor:
        "Take 1.5 kW for each 1 kW GPU at the site, more or less. So 10,000 GPUs of 1 kW need about 15 MW.",
    };
  },
};
