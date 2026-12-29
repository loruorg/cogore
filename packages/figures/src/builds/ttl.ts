import type { FigureBuild } from "../figure";
import { ttlFigure } from "../figures/ttl";
import { num, span } from "../models/format";
import { TTL, ttl } from "../models/ttl";

const ttlBuild: FigureBuild = {
  build: ttlFigure,
  end: (locale) => {
    const model = ttl(TTL.start);
    return { ttl: span(model.seconds, locale), lookups: num(model.lookupsPerHour, locale) };
  },
};
export default ttlBuild;
