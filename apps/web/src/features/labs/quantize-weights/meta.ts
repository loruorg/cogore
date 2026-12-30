import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "quantize-weights",
  topic: "Weight quantization",
  title: "Fit the weights to a grid",
  goal: "Keep the outlier at 8 and reduce mean squared error below 0.05.",
  track: "inference",
  height: [600, 528],
};
