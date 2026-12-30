import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "chunk-budget",
  topic: "Chunked prefill",
  title: "Cut a long prompt into steps",
  goal: "Set the chunk for a first token by 185 ms and gaps under 20 ms.",
  track: "inference",
  height: [484, 480],
};
