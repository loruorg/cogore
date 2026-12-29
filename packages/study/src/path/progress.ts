import type { Step } from "./schema.ts";

/** Why a lesson is skipped. The path shows it, and review checks it. */
export type SkipReason =
  /** Right answers on the lesson itself. */
  | { kind: "answers"; right: number; asked: number }
  /** Right answers on lessons that need this one. */
  | { kind: "needed-by"; lessons: string[] }
  /** The learner said so, with no test. */
  | { kind: "self" };

export type LessonStatus = "open" | "done" | "skipped" | "reopened";
export interface LessonState {
  status: LessonStatus;
  /** When the status began (ISO time). */
  at: string;
  /** Only for `skipped`. */
  reason?: SkipReason;
  /** Only for `reopened`: the review card that failed. */
  card?: string;
}

export type StepKind = "lesson" | "level" | "code" | "workshop" | "case" | "drill" | "proof";
const kinds: readonly StepKind[] = [
  "lesson",
  "level",
  "code",
  "workshop",
  "case",
  "drill",
  "proof",
];
/** The kind and the id of a step: `{ lesson: "logs" }` is `["lesson", "logs"]`. */
export function stepParts(step: Step): [StepKind, string] {
  const kind = kinds.find((name) => name in step) as StepKind;
  return [kind, (step as Record<string, string>)[kind] as string];
}

export interface PathShape {
  id: string;
  modules: readonly { id: string; steps: readonly Step[] }[];
}
export interface Count {
  total: number;
  done: number;
  skipped: number;
  /** Lessons that a failed review card opened again. They are not done. */
  reopened: number;
  /** Minutes of the steps that are left, when `minutes` is given. */
  minutesLeft: number;
}
export interface PathProgress extends Count {
  modules: (Count & { id: string; status: "open" | "started" | "skipped" | "done" })[];
  /** The first step that is left, or null at the end of the path. */
  next: { module: string; step: Step } | null;
}

/** The state of each module and of the path. A lesson that is in two modules counts in both. */
export function pathProgress(
  path: PathShape,
  status: (step: Step) => LessonStatus,
  minutes: (step: Step) => number = () => 0,
): PathProgress {
  const empty = (): Count => ({ total: 0, done: 0, skipped: 0, reopened: 0, minutesLeft: 0 });
  const whole = empty();
  let next: PathProgress["next"] = null;
  const modules = path.modules.map((module) => {
    const count = empty();
    for (const step of module.steps) {
      const now = status(step);
      const left = now === "open" || now === "reopened";
      if (left) next ??= { module: module.id, step };
      for (const target of [count, whole]) {
        target.total += 1;
        if (now !== "open") target[now] += 1;
        if (left) target.minutesLeft += minutes(step);
      }
    }
    const complete = count.done + count.skipped;
    return {
      ...count,
      id: module.id,
      status:
        complete === count.total
          ? count.skipped === count.total
            ? ("skipped" as const)
            : ("done" as const)
          : complete || count.reopened
            ? ("started" as const)
            : ("open" as const),
    };
  });
  return { ...whole, modules, next };
}
