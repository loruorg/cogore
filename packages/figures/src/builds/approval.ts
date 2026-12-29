import type { FigureBuild } from "../figure";
import { approvalFigure } from "../figures/approval";
import { APPROVAL, approval } from "../models/approval";
import { num } from "../models/format";

const approvalBuild: FigureBuild = {
  build: approvalFigure,
  end: (locale, words) => {
    const model = approval(APPROVAL.start);
    return {
      mode: words[model.mode] ?? "",
      held: num(model.held, locale),
      total: num(APPROVAL.workers, locale),
      verdict: words[model.verdict] ?? "",
    };
  },
};
export default approvalBuild;
