import { readFileSync } from "node:fs";
export const tailLevel = JSON.parse(
  readFileSync(
    new URL("../../../packages/content/levels/scale/scale-15.json", import.meta.url),
    "utf8",
  ),
);
export const tailWords = JSON.parse(
  readFileSync(
    new URL("../../../packages/content/text/en/levels/scale/scale-15.json", import.meta.url),
    "utf8",
  ),
);
export const tailEstimates = () =>
  [
    [1, 0],
    [tailLevel.estimate.answer * 0.6, 1],
    [tailLevel.estimate.answer * 0.8, 2],
    [tailLevel.estimate.answer * 0.95, 3],
    [tailLevel.estimate.answer, 3],
  ] as const;
