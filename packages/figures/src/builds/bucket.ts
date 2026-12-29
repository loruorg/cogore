import type { FigureBuild } from "../figure";
import { bucketFigure } from "../figures/bucket";
import { BUCKET, bucket } from "../models/bucket";
import { num, span } from "../models/format";

const bucketBuild: FigureBuild = {
  build: bucketFigure,
  end: (locale) => {
    const model = bucket(BUCKET.start);
    return { rate: num(model.rate, locale), time: span(model.searchSeconds, locale) };
  },
};
export default bucketBuild;
