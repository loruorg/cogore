import type { FigureBuild } from "../figure";
import { queueFigure } from "../figures/chapters";
import { QUEUE, queueSteady, queueWait } from "../models/chapters";
import { latency, num } from "../models/format";

const queues: FigureBuild = {
  build: (label) => queueFigure(label, QUEUE.start),
  end: (locale) => {
    const depth = queueSteady(QUEUE.start);
    return {
      workers: num(QUEUE.start, locale),
      depth: num(Math.round(depth), locale),
      wait: latency(queueWait(depth, QUEUE.start), locale),
    };
  },
};
export default queues;
