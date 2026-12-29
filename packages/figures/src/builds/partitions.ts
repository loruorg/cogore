import type { FigureBuild } from "../figure";
import { shardsFigure } from "../figures/chapters";
import { SHARDS, shardLoads } from "../models/chapters";
import { percent } from "../models/format";

const partitions: FigureBuild = {
  build: (label) => shardsFigure(label, SHARDS.start),
  end: (locale) => ({
    share: percent(SHARDS.start, locale),
    util: percent(Math.max(...shardLoads(SHARDS.start)), locale),
  }),
};
export default partitions;
