import type { FigureBuild } from "../figure";
import { ringFigure } from "../figures/ring";
import { num } from "../models/format";
import { moved, RING } from "../models/ring";

const ring: FigureBuild = {
  build: ringFigure,
  end: (locale, words) => ({
    mode: words.ring ?? "",
    from: num(RING.start - 1, locale),
    to: num(RING.start, locale),
    moved: num(moved(RING.start, "ring").length, locale),
    keys: num(RING.keys, locale),
  }),
};
export default ring;
