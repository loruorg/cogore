/** Browser-safe part of the study system: the content types and the engines. */
export type { Case } from "./interview/schema.ts";
export { evaluate } from "./lesson/arithmetic.ts";
export type { Ask, Card, Code, Lesson, Question, Section } from "./lesson/schema.ts";
export { lessonDepths } from "./path/depth.ts";
export {
  type LessonState,
  type LessonStatus,
  type PathProgress,
  type PathShape,
  pathProgress,
  type SkipReason,
  type StepKind,
  stepParts,
} from "./path/progress.ts";
export { mixedTest, proofLength, proofPass } from "./path/proof.ts";
export {
  type PathStage,
  type ResolvedCourse,
  type ResolvedModule,
  type ResolvedPath,
  type ResolvedStep,
  resolvePaths,
  type StepContent,
  stepOf,
} from "./path/resolve.ts";
export type { Course, Path, Step, Track } from "./path/schema.ts";
export type { Workshop } from "./workshop/schema.ts";
