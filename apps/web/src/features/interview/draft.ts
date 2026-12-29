import type { Mark, RoundClock } from "@cogore/study/interview";
import * as v from "valibot";

/**
 * The open round of a case, kept on this device only. A reload or a closed phone browser
 * does not lose 40 minutes of notes.
 */
export interface Estimate {
  id: number;
  label: string;
  sum: string;
}
export interface Moment {
  id: number;
  line: string;
  at: number;
}
export interface Draft {
  timeline: Moment[];
  clock: RoundClock;
  /** Indexes of the questions that the learner asked. */
  asked: number[];
  /** How many changes the interviewer made, and which answers are open. */
  turns: number;
  compared: number[];
  notes: string;
  estimates: Estimate[];
  marks: Record<string, Mark>;
  scoring: boolean;
}
const count = v.pipe(v.number(), v.integer(), v.minValue(0));
const DraftSchema = v.object({
  clock: v.object({
    phase: count,
    spent: v.array(v.pipe(v.number(), v.minValue(0))),
    since: v.nullable(v.number()),
  }),
  timeline: v.optional(
    v.array(
      v.object({
        id: count,
        line: v.pipe(v.string(), v.regex(/^(?:open|think|check|(?:phase|turn|ask|answer)\d+)$/u)),
        at: count,
      }),
    ),
    [{ id: 0, line: "open", at: 0 }],
  ),
  asked: v.array(count),
  turns: count,
  compared: v.array(count),
  notes: v.string(),
  estimates: v.array(v.object({ id: v.number(), label: v.string(), sum: v.string() })),
  marks: v.record(v.string(), v.picklist(["weak", "senior", "staff"])),
  scoring: v.boolean(),
});
const key = (id: string) => `cogore:interview-round:${id}`;

/** Null when nothing is saved, or when the plan of the case changed since then. */
export function readDraft(id: string, phases: number): Draft | null {
  try {
    const read = v.safeParse(DraftSchema, JSON.parse(localStorage.getItem(key(id)) ?? "null"));
    return read.success &&
      read.output.clock.spent.length === phases &&
      read.output.clock.phase < phases
      ? read.output
      : null;
  } catch {
    return null;
  }
}
export function saveDraft(id: string, draft: Draft | null) {
  try {
    if (draft) localStorage.setItem(key(id), JSON.stringify(draft));
    else localStorage.removeItem(key(id));
  } catch {
    // Private mode or a full disk: the round stays in this page only.
  }
}

export function currentLine(timeline: readonly Moment[], thinking: boolean) {
  for (let i = timeline.length - 1; i >= 0; i--) {
    const line = timeline[i]?.line;
    if (line && (thinking || line !== "think")) return line;
  }
  return "open";
}
