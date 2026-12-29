import type { FigureBuild } from "../figure";
import { ranksFigure } from "../figures/ranks";
import { num } from "../models/format";
import { RANKS, rankOf, sameScore } from "../models/ranks";

const ranks: FigureBuild = {
  build: ranksFigure,
  end: (locale) => ({
    score: num(RANKS.start, locale),
    rank: num(rankOf(RANKS.start), locale),
    n: num(RANKS.others.length + 1, locale),
    same: num(sameScore(RANKS.start), locale),
  }),
};
export default ranks;
