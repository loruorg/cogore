import type { FigureBuild } from "../figure";
import { planetFigure } from "../figures/planet";
import { latency, num } from "../models/format";
import { DEFAULT_ROUTE, route } from "../models/planet";

const planet: FigureBuild = {
  build: planetFigure,
  end: (locale, words) => {
    const path = route(DEFAULT_ROUTE);
    return {
      route: words[DEFAULT_ROUTE] ?? "",
      km: num(path.km, locale),
      ms: latency(path.ms, locale),
    };
  },
};
export default planet;
