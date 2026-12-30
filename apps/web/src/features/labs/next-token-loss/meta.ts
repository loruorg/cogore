import type { LabMeta } from "../lab";

export const meta: LabMeta = {
  id: "next-token-loss",
  topic: "Cross-entropy next-token loss",
  title: "Price a prediction",
  goal: "Raise the true token's score until loss falls below 0.1 nats.",
  track: "pretraining",
  height: [470, 380],
};
