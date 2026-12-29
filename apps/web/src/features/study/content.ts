import {
  type Lesson,
  proofLength,
  type ResolvedCourse,
  type ResolvedPath,
  resolvePaths,
  type StepContent,
  type StepKind,
} from "@cogore/study";
import { drills } from "@cogore/study/drill";
import { readStudy, type Study } from "@cogore/study/node";
import { readBossLevels } from "../../lib/boss-content";
import { translator } from "../../lib/i18n-core";
import { readLevelMap } from "../../lib/map-content";
import { problemPath } from "../code/problem";
import { readProblems } from "../code/problems";
import { labs } from "../labs/registry";

/**
 * Build only. The study content of this site build, read once: every page takes lessons and
 * paths from here. What a step or a lesson names but the build does not have drops out.
 */
export interface StudyContent extends Omit<Study, "paths" | "courses"> {
  courses: ResolvedCourse[];
  paths: ResolvedPath[];
  lesson: ReadonlyMap<string, Lesson>;
  /** The lessons that name a lab in a section, by lab ID. */
  labLessons: ReadonlyMap<string, Lesson[]>;
}

/** Board levels and drills have no authored length: the usual time of a first solve. */
const levelMinutes = [5, 6, 8, 10, 12];
const drillMinutes = 5;

let content: StudyContent | undefined;
export function studyContent(): StudyContent {
  content ??= read();
  return content;
}

function read(): StudyContent {
  const study = readStudy();
  const known = new Set(study.lessons.map((lesson) => lesson.id));
  const labIds = new Set(labs.map((lab) => lab.id));
  const lessons = study.lessons.map(
    (lesson): Lesson => ({
      ...lesson,
      requires: lesson.requires.filter((id) => known.has(id)),
      sections: lesson.sections.map(({ lab, ...section }) =>
        lab && labIds.has(lab) ? { ...section, lab } : section,
      ),
    }),
  );
  const index = (kind: StepKind, rows: readonly (StepContent & { id: string })[]) =>
    rows.map(({ id, ...row }) => [`${kind}:${id}`, row] as const);
  const steps = new Map<string, StepContent>([
    ...index(
      "lesson",
      lessons.map(({ id, title, minutes }) => ({ id, title, minutes, href: `/lessons/${id}` })),
    ),
    ...index(
      "level",
      [...readLevelMap(), ...readBossLevels()].map(({ id, title, difficulty }) => ({
        id,
        title,
        minutes: levelMinutes[difficulty - 1] ?? 10,
        href: `/play/${id}`,
      })),
    ),
    ...index(
      "code",
      readProblems().map(({ id, title, minutes }) => ({
        id,
        title,
        minutes,
        href: problemPath(id),
      })),
    ),
    ...index(
      "workshop",
      study.workshops.map(({ id, title, minutes }) => ({
        id,
        title,
        minutes,
        href: `/workshops/${id}`,
      })),
    ),
    ...index(
      "case",
      study.cases.map(({ id, title, minutes }) => ({
        id,
        title,
        minutes,
        href: `/interview/${id}`,
      })),
    ),
    ...index(
      "drill",
      drills.map(({ id, title }) => ({
        id,
        title,
        minutes: drillMinutes,
        href: `/drills?drill=${id}`,
      })),
    ),
  ]);
  const t = translator();
  const { paths, courses, dropped } = resolvePaths(
    study,
    (kind, id) => steps.get(`${kind}:${id}`),
    ({ id, title }) => ({
      title: t("courses.proofTitle", { title }),
      minutes: proofLength,
      href: `/courses/${id}/proof`,
    }),
  );
  if (dropped.length)
    console.info(
      `[study] ${dropped.length} path steps have no content and are left out:\n  ${dropped.join("\n  ")}`,
    );
  const labLessons = new Map<string, Lesson[]>();
  for (const lesson of lessons)
    for (const { lab } of lesson.sections)
      if (lab) labLessons.set(lab, [...(labLessons.get(lab) ?? []), lesson]);
  // Lessons come in the order in which the paths teach them. The rest follow by name.
  const place = new Map<string, number>();
  for (const path of paths)
    for (const step of path.modules.flatMap((module) => module.steps))
      if (step.kind === "lesson" && !place.has(step.id)) place.set(step.id, place.size);
  const trackOrder = new Map(study.tracks.map((track, index) => [track.id, index]));
  lessons.sort(
    (a, b) =>
      (trackOrder.get(a.track) ?? 0) - (trackOrder.get(b.track) ?? 0) ||
      (place.get(a.id) ?? 1e4) - (place.get(b.id) ?? 1e4),
  );
  return {
    ...study,
    lessons,
    paths,
    courses,
    lesson: new Map(lessons.map((lesson) => [lesson.id, lesson])),
    labLessons,
  };
}
