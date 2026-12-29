import { builds } from "@cogore/figures";
import { type StageInput, stagesData } from "@cogore/figures/models/stages";

/**
 * Build only. A small static picture of a staged run: the given parts of the last stage, no
 * card and no live code. The list pages show it beside each challenge.
 */
export function stagesThumb(levels: readonly StageInput[]): string {
  return builds.stages.build("", { data: stagesData(levels), thumb: true }).svg;
}
