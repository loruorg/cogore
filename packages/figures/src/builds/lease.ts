import type { FigureBuild } from "../figure";
import { leaseFigure } from "../figures/lease";
import { LEASE, lease } from "../models/lease";

const leaseBuild: FigureBuild = {
  build: leaseFigure,
  end: (_locale, words) => {
    const model = lease(LEASE.start);
    return {
      mode: words[model.fencing ? "on" : "off"] ?? "",
      lease: `${model.leaseS} s`,
      old: String(model.old),
      verdict: words[model.accepted ? "accepted" : "rejected"] ?? "",
    };
  },
};
export default leaseBuild;
