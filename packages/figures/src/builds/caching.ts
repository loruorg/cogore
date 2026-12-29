import type { FigureBuild } from "../figure";
import { cachingFigure } from "../figures/chapters";
import { CACHE, caching } from "../models/chapters";
import { latency, num, percent } from "../models/format";

const cache: FigureBuild = {
  build: cachingFigure,
  end: (locale) => {
    const model = caching(CACHE.start);
    return {
      keys: num(model.kept, locale),
      hit: percent(model.hit, locale),
      mean: latency(model.meanMs, locale),
    };
  },
};
export default cache;
