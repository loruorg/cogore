import type { LabMeta } from "../lab";
export const meta: LabMeta = {
  id: "backward-pass",
  title: "Trace two paths to one gradient",
  goal: "Send gradients back until x has zero gradient but loss stays positive.",
  track: "networks",
  height: [702, 647],
};
