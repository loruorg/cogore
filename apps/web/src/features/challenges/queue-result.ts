import type { LevelSpec, WorkQueueAnyView } from "@cogore/schema";

export function queuePassed(view: WorkQueueAnyView): boolean {
  return view.result.modelVersion === "work-queue/2" ? view.result.passed : view.result.pass;
}
export function queueModelMatches(view: WorkQueueAnyView, level: LevelSpec): boolean {
  if (level.lab?.kind !== "workQueue") return false;
  const schema = level.lab.source.schema;
  return (
    (schema === 1 && view.result.modelVersion === "work-queue/1") ||
    (schema === 2 && view.result.modelVersion === "work-queue/2")
  );
}
