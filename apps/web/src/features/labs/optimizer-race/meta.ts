import type { LabMeta } from "../lab";

export const meta: LabMeta = {
  id: "optimizer-race",
  topic: "SGD, momentum and Adam",
  title: "Race down a narrow valley",
  goal: "Set the learning rate to get all three losses below 0.05 in 60 steps.",
  track: "pretraining",
  height: [425, 412],
};
