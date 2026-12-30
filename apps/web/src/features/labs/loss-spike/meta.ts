import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "loss-spike",
  topic: "Loss spikes in LLM training",
  title: "Stop a loss spike",
  goal: "Repair the fault to get a gradient norm below 0.05 at step 12.",
  track: "pretraining",
  height: [616, 580],
};
