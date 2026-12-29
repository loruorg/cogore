import type { FigureBuild } from "../figure";
import { batchFigure } from "../figures/batch";
import { BATCH, batch, jobTime } from "../models/batch";
import { fill, num } from "../models/format";

const batchBuild: FigureBuild = {
  build: batchFigure,
  end: (locale, words) => {
    const model = batch(BATCH.start);
    return {
      workers: fill(words[model.workers === 1 ? "worker" : "workers"] ?? "", {
        n: num(model.workers, locale),
      }),
      time: jobTime(model.seconds, locale),
      card: num(BATCH.cardMbps, locale),
    };
  },
};
export default batchBuild;
