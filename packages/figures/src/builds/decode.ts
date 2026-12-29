import type { FigureBuild } from "../figure";
import { decodeFigure } from "../figures/decode";
import { DECODE, decode } from "../models/decode";
import { latency, num } from "../models/format";

const decodeBuild: FigureBuild = {
  build: decodeFigure,
  end: (locale) => {
    const model = decode(DECODE.start);
    return {
      batch: num(model.batch, locale),
      rate: num(model.tokensPerSecond, locale),
      time: latency(model.answerMs, locale),
    };
  },
};
export default decodeBuild;
