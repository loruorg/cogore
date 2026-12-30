/**
 * An interactive lab: one idea the learner can move. Each lab is a folder
 * `features/labs/<id>/` with three files:
 * - `meta.ts`  exports `meta: LabMeta`
 * - `still.ts` exports `still(): string`, the complete static picture as SVG or HTML. It runs
 *   at build time (no DOM) and shows a useful state with JavaScript off or in print.
 * - `live.ts`  exports `mount: LabMount`. It loads when the lab comes near the screen, replaces
 *   the still in the same box and returns a function that stops everything it started.
 * An optional `style.css` with class names that start with `lab-<id>-`. A page carries only the
 * styles of the labs that it shows (registry.ts).
 */
export interface LabMeta {
  id: string;
  /** The subject in the words of a search, at most 45 characters: "Speculative decoding". */
  topic: string;
  /** What the learner does, at most 48 characters: "Move the cutoff". */
  title: string;
  /** One sentence: what to look for. At most 150 characters. */
  goal: string;
  /** The track ID the lab belongs to in the lab index. */
  track: string;
  /** The height the box reserves, in CSS pixels, at 390 px and at 720 px wide. */
  height: readonly [phone: number, wide: number];
}
export interface LabEnv {
  /** True when the OS or the in-app setting asks for less motion. Show end states then. */
  readonly calm: boolean;
  /** Aborts when the lab stops. Pass it to `addEventListener`. */
  readonly signal: AbortSignal;
}
export type LabMount = (stage: HTMLElement, env: LabEnv) => () => void;
