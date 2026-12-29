import type { FigureBuild } from "../figure";
import { storyEnd, storyFigure } from "../figures/story";
import { latency, percent } from "../models/format";

const story: FigureBuild = {
  build: storyFigure,
  end: (locale) => {
    const end = storyEnd();
    return { p99: latency(end.p99, locale), load: percent(end.load, locale) };
  },
};
export default story;
