import type { FigureBuild } from "../figure";
import { datacenterFigure } from "../figures/datacenter";
import { DC_START, PLACEMENT_IDS, survivors } from "../models/datacenter";
import { num } from "../models/format";

const datacenter: FigureBuild = {
  build: datacenterFigure,
  end: (locale, words) => {
    const live = survivors(DC_START, 0);
    return {
      place: words[PLACEMENT_IDS[DC_START] ?? "two-rows"] ?? "",
      up: num(live.up, locale),
      total: num(live.total, locale),
      verdict: words[live.served ? "served" : "short"] ?? "",
    };
  },
};
export default datacenter;
