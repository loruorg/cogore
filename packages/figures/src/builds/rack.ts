import type { FigureBuild } from "../figure";
import { rackFigure } from "../figures/rack";
import { kilowatts } from "../models/format";
import { RACK, rackFeeds } from "../models/rack";

const rack: FigureBuild = {
  build: rackFigure,
  end: (locale) => {
    const feeds = rackFeeds(RACK.startW, true);
    return {
      a: kilowatts(feeds.a, locale),
      b: kilowatts(feeds.b, locale),
      limit: kilowatts(RACK.feedLimitW, locale),
    };
  },
};
export default rack;
