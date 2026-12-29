import { random } from "../kit/motion";

export const gpus = 1024;
export const budget = 1000;
export const seed = 45;
export const incidents = [
  {
    name: "Repeated shard",
    log: "Shard 19 ran four times. The loader cursor has stopped.",
    action: "Restore cursor",
    minutes: 8,
    trap: "Cut the rate",
    why: "Restore the data position and replay fresh tokens.",
  },
  {
    name: "Bad node",
    log: "Node 73 reports memory errors. Other ranks wait at the barrier.",
    action: "Replace node",
    minutes: 12,
    trap: "Add prefetch",
    why: "One slow rank delays every worker.",
  },
  {
    name: "Expert collapse",
    log: "Expert 3 gets 75% of tokens. Four experts share this layer.",
    action: "Restore balance",
    minutes: 9,
    trap: "Raise capacity",
    why: "Restore router balance to remove the hot path.",
  },
  {
    name: "Scale overflow",
    log: "FP16 peak exceeds 65,504. The optimizer skips each update.",
    action: "Halve scale",
    minutes: 1,
    trap: "Clip later",
    why: "Reduce the scale before the backward pass.",
  },
  {
    name: "Slow storage",
    log: "The input queue is empty. Reads fell to 4 MB/s across the job.",
    action: "Use local cache",
    minutes: 4,
    trap: "Restart ranks",
    why: "Feed the GPUs from the local copy.",
  },
  {
    name: "Silent corruption",
    log: "Repeat checks on node 18 disagree. Hardware checks pass.",
    action: "Isolate and rewind",
    minutes: 18,
    trap: "Save state",
    why: "Remove the node and load the last verified state.",
  },
] as const;
export type Incident = (typeof incidents)[number];
export function order(key: number) {
  const draw = random(key);
  return incidents
    .map((item) => ({ item, rank: draw() }))
    .sort((a, b) => a.rank - b.rank)
    .map((row) => row.item);
}
// A binary context split with 16 equally likely continuations on each branch.
// The model learns one logit by SGD. The norm is the unscaled, pre-clip norm.
export function samples(key: number, round: number, incident: Incident) {
  const draw = random(key + round * 97);
  let logit = 0.3 + 0.1 * round;
  return Array.from({ length: 64 }, (_, i) => {
    const fault = i >= 48 ? incident.name : null;
    const p = 1 / (1 + Math.exp(-logit));
    const target =
      fault === "Scale overflow"
        ? p - 0.16
        : fault === "Repeated shard"
          ? 1
          : 0.84 + (draw() - 0.5) * 0.24;
    const loss = Math.log(16) - target * Math.log(p) - (1 - target) * Math.log1p(-p);
    const gradient = p - target;
    const scale = fault === "Scale overflow" ? 2 ** 19 : 2 ** 14;
    const overflow = Math.abs(gradient) * scale > 65504;
    if (!overflow) logit -= 0.28 * gradient;
    // 24B active parameters, 360 TFLOP/s per GPU. 4 bytes per token.
    const compute = (gpus * 360e12) / (6 * 24e9);
    const load = fault === "Expert collapse" ? 0.75 / 0.25 : fault === "Bad node" ? 4 : 1;
    const rate = Math.min(compute / load, fault === "Slow storage" ? 4e6 / 4 : Infinity);
    return {
      step: 12000 + round * 3000 + i,
      loss,
      norm: Math.abs(gradient),
      rate,
      overflow,
      node: fault === "Bad node" ? 73 : fault === "Silent corruption" ? 18 : 0,
    };
  });
}
export const hours = (minutes: number) => Math.round((minutes * gpus) / 60);
export function choices(incident: Incident, key: number, round: number) {
  const repair = { name: incident.action, minutes: incident.minutes, fix: true };
  const trap = { name: incident.trap, minutes: 3, fix: false };
  const wait = { name: "Wait", minutes: 1, fix: false };
  const list = [repair, trap, wait];
  const shift = Math.floor(random(key + round)() * 3);
  return list.slice(shift).concat(list.slice(0, shift));
}
// The safety check catches an unresolved fault after 15 minutes and forces repair.
export function decide(incident: Incident, choice: ReturnType<typeof choices>[number]) {
  const minutes = choice.minutes + (choice.fix ? 0 : 15 + incident.minutes);
  return { name: incident.name, action: choice.name, fix: choice.fix, minutes, why: incident.why };
}
export type Entry = ReturnType<typeof decide>;
