import type { FigureBuild } from "../figure";
import { docsFigure } from "../figures/docs";
import { DOCS, docs } from "../models/docs";
import { fill, latency, num } from "../models/format";

const docsBuild: FigureBuild = {
  build: docsFigure,
  end: (locale, words) => {
    const model = docs(DOCS.start);
    const places = (n: number) =>
      fill(words[n === 1 ? "place" : "places"] ?? "", { n: num(n, locale) });
    return {
      model: words[model.model] ?? "",
      reads: places(model.reads),
      read: latency(model.readMs, locale),
      writes: places(model.writes),
    };
  },
};
export default docsBuild;
