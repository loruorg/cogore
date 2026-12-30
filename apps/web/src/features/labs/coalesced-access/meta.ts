import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "coalesced-access",
  topic: "GPU memory coalescing",
  title: "Line up a warp read",
  goal: "Align 32 words for four memory transactions.",
  track: "hardware",
  height: [558, 448],
};
