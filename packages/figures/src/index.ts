/**
 * Isometric figures: small board-world objects whose working is the concept. The build
 * side draws static SVG; `./live/<kind>` moves it in the browser. `./words` is plain
 * data for client bundles.
 */
export type { BuiltFigure, FigureKind } from "./figure";
export { storyEnd, storyFigure } from "./figures/story";
export { fill, latency, num, percent } from "./models/format";
export { p99 } from "./models/story";
export { builds, type FigureBuild } from "./registry";
export { escapeText } from "./svg";
