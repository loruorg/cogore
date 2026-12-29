import type { FigureBuild } from "../figure";
import { chipFigure } from "../figures/chip";
import { CHIP_START, chipRead } from "../models/chip";
import { nanos } from "../models/format";

const chip: FigureBuild = {
  build: chipFigure,
  end: (locale, words) => {
    const read = chipRead(CHIP_START);
    return { level: words[read.id] ?? "", time: nanos(read.ns, locale) };
  },
};
export default chip;
