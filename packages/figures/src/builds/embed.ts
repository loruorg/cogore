import type { FigureBuild } from "../figure";
import { embedFigure } from "../figures/embed";
import { EMBED, embed, embedTime } from "../models/embed";
import { fill, num } from "../models/format";

const embedBuild: FigureBuild = {
  build: embedFigure,
  end: (locale, words) => {
    const model = embed(EMBED.start, EMBED.batch);
    return {
      gpus: fill(words[model.gpus === 1 ? "gpu" : "gpus"] ?? "", { n: num(model.gpus, locale) }),
      batch: num(model.batch, locale),
      time: embedTime(model.seconds, locale),
      cost: num(model.cost, locale, 1),
    };
  },
};
export default embedBuild;
