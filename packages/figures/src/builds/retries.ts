import type { FigureBuild } from "../figure";
import { retriesFigure } from "../figures/retries";
import { num } from "../models/format";
import { RETRY, retryPeak } from "../models/retries";

const retries: FigureBuild = {
  build: retriesFigure,
  end: (locale, words) => ({
    retries: num(RETRY.start, locale),
    jitter: words.nojitter ?? "",
    peak: num(retryPeak(RETRY.start, false), locale, 1),
  }),
};
export default retries;
