import type { FigureBuild } from "../figure";
import { canaryFigure } from "../figures/canary";
import { CANARY, canary } from "../models/canary";
import { num, percent, span } from "../models/format";

const canaryBuild: FigureBuild = {
  build: canaryFigure,
  end: (locale, words) => {
    const model = canary(CANARY.start);
    return {
      mode: words[model.on ? "on" : "off"] ?? "",
      share: percent(model.share, locale),
      time: span(model.seconds, locale),
      failed: num(model.failed, locale),
    };
  },
};
export default canaryBuild;
