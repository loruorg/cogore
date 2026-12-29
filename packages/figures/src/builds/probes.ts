import type { FigureBuild } from "../figure";
import { probesFigure } from "../figures/probes";
import { percent } from "../models/format";
import { PROBES, probes } from "../models/probes";

const probesBuild: FigureBuild = {
  build: probesFigure,
  end: (locale, words) => {
    const model = probes(PROBES.start);
    return {
      mode: words[model.all ? "all" : "one"] ?? "",
      cpu: percent(model.use.cpu, locale),
      disk: model.all ? percent(model.use.disk, locale) : (words.none ?? ""),
      verdict: words[model.found ? "found" : "hidden"] ?? "",
    };
  },
};
export default probesBuild;
