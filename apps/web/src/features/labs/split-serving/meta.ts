import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "split-serving",
  topic: "Disaggregated prefill and decode",
  title: "Split the serving pool",
  goal: "Serve 20 requests/s and get the last reply in under 400 ms.",
  track: "inference",
  height: [464, 556],
};
