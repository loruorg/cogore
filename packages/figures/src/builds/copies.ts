import type { FigureBuild } from "../figure";
import { copiesFigure } from "../figures/chapters";
import { COPIES, commitMs } from "../models/chapters";
import { latency, num } from "../models/format";

const copies: FigureBuild = {
  build: (label) => copiesFigure(label, COPIES.start),
  end: (locale) => ({
    w: num(COPIES.start, locale),
    commit: latency(commitMs(COPIES.start), locale),
  }),
};
export default copies;
