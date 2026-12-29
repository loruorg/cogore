import type { FigureBuild } from "../figure";
import { notfoundFigure } from "../figures/notfound";

const notfound: FigureBuild = {
  build: notfoundFigure,
  end: () => ({}),
};
export default notfound;
