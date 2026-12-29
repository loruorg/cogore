import { type Drill, given } from "../drill.ts";
import { num } from "../number.ts";
import { seeded } from "../random.ts";

export const clippedObjective: Drill = {
  id: "clipped-objective",
  title: "Clipped policy objective",
  track: "rl",
  lessons: ["trust-regions-and-ppo", "rlhf-with-ppo"],
  generate(seed) {
    const random = seeded(seed);
    const before = random.range(-3, -1, 0.1);
    const change = random.pick([-0.5, -0.4, -0.3, -0.1, 0.1, 0.2, 0.3, 0.4, 0.5]);
    const after = Number((before + change).toFixed(1));
    const advantage = random.pick([-2, -1.5, -1, -0.5, 0.5, 1, 1.5, 2]);
    const clip = random.pick([0.1, 0.2]);
    const ratio = Math.exp(change);
    const held = Math.min(1 + clip, Math.max(1 - clip, ratio));
    const answer = Math.min(ratio * advantage, held * advantage);
    const flat = answer !== ratio * advantage;
    return {
      prompt: "Compute the clipped objective of one action. The optimizer makes it larger.",
      given: [
        given("Log probability before", before),
        given("Log probability now", after),
        given("Advantage", advantage),
        given("Clip range", clip),
      ],
      answer,
      unit: "",
      tolerance: 0.03,
      steps: [
        `Ratio: e^(${after} - (${before})) = e^${change} = ${num(ratio)}.`,
        `Clipped ratio, between ${num(1 - clip)} and ${num(1 + clip)}: ${num(held)}.`,
        `Plain term: ${num(ratio)} × ${advantage < 0 ? `(${advantage})` : advantage} = ${num(ratio * advantage)}. Clipped term: ${num(held)} × ${advantage < 0 ? `(${advantage})` : advantage} = ${num(held * advantage)}.`,
        `The smaller one counts: ${num(answer)}. ${flat ? "The clip holds, so this action gives no gradient." : "The plain term counts, so this action still gives a gradient."}`,
      ],
      anchor:
        "e^x is near 1 + x for a small change. The clip stops only moves that already went in the good direction. It never stops the repair of a bad move.",
    };
  },
};
