import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "layout-planner",
  topic: "Parallel layout for LLM training",
  title: "Fold a model onto 64 GPUs",
  goal: "Fit 70B parameters in 80 GB per GPU and finish a step in 4 s.",
  track: "distributed",
  height: [558, 448],
};
