import type { FigureBuild } from "../figure";
import { quorumFigure } from "../figures/quorum";
import { num } from "../models/format";
import { overlap, QUORUM } from "../models/quorum";

const quorum: FigureBuild = {
  build: quorumFigure,
  end: (locale, words) => ({
    w: num(QUORUM.w, locale),
    r: num(QUORUM.r, locale),
    n: num(QUORUM.n, locale),
    verdict: words[overlap(QUORUM.w, QUORUM.r) > 0 ? "fresh" : "stale"] ?? "",
  }),
};
export default quorum;
