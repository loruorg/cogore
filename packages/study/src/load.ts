import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import * as v from "valibot";
import { parse } from "yaml";
import { type Case, CaseSchema } from "./interview/schema.ts";
import { type Lesson, LessonSchema } from "./lesson/schema.ts";
import {
  type Course,
  CourseSchema,
  type Path,
  PathSchema,
  type Track,
  TracksSchema,
} from "./path/schema.ts";
import { type Workshop, WorkshopSchema } from "./workshop/schema.ts";

/** Build only (Node). Reads and checks the study content in `packages/content/study`. */
export function studyFolder(start = process.cwd()): string {
  for (let folder = start; ; folder = dirname(folder)) {
    if (existsSync(join(folder, "pnpm-workspace.yaml")))
      return join(folder, "packages/content/study");
    if (dirname(folder) === folder) throw new Error("The workspace root is not found.");
  }
}

export function parseFile<T extends v.GenericSchema>(schema: T, file: string): v.InferOutput<T> {
  const result = v.safeParse(schema, parse(readFileSync(file, "utf8")));
  if (result.success) return result.output;
  const lines = result.issues.map((issue) => `${v.getDotPath(issue) ?? "root"}: ${issue.message}`);
  throw new TypeError(lines.join("\n  "));
}

const names = (folder: string) => (existsSync(folder) ? readdirSync(folder).sort() : []);
const folders = (folder: string) =>
  existsSync(folder)
    ? readdirSync(folder, { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => entry.name)
        .sort()
    : [];
const yamlFiles = (folder: string) =>
  names(folder)
    .filter((name) => name.endsWith(".yaml"))
    .map((name) => ({ name: name.slice(0, -5), file: join(folder, name) }));

export interface WorkshopSource extends Workshop {
  starter: string;
  solution: string;
}
export interface Study {
  tracks: Track[];
  lessons: Lesson[];
  courses: Course[];
  paths: Path[];
  cases: Case[];
  workshops: WorkshopSource[];
}
export interface Source {
  file: string;
  kind: "lesson" | "course" | "path" | "case" | "workshop";
  read(): void;
}

/** Every content file with the function that reads it into `study`. */
export function studySources(study: Study, folder = studyFolder()): Source[] {
  const named = (id: string, name: string) => {
    if (id !== name) throw new Error(`The id ${id} must match the name ${name}.`);
  };
  return [
    ...folders(join(folder, "lessons")).flatMap((track) =>
      yamlFiles(join(folder, "lessons", track)).map(({ name, file }) => ({
        file,
        kind: "lesson" as const,
        read() {
          const lesson = parseFile(LessonSchema, file);
          named(lesson.id, name);
          named(lesson.track, track);
          study.lessons.push(lesson);
        },
      })),
    ),
    ...yamlFiles(join(folder, "courses")).map(({ name, file }) => ({
      file,
      kind: "course" as const,
      read() {
        const course = parseFile(CourseSchema, file);
        named(course.id, name);
        study.courses.push(course);
      },
    })),
    ...yamlFiles(join(folder, "paths")).map(({ name, file }) => ({
      file,
      kind: "path" as const,
      read() {
        const path = parseFile(PathSchema, file);
        named(path.id, name);
        study.paths.push(path);
      },
    })),
    ...yamlFiles(join(folder, "cases")).map(({ name, file }) => ({
      file,
      kind: "case" as const,
      read() {
        const item = parseFile(CaseSchema, file);
        named(item.id, name);
        study.cases.push(item);
      },
    })),
    ...folders(join(folder, "workshops")).map((name) => {
      const home = join(folder, "workshops", name);
      const file = join(home, "workshop.yaml");
      return {
        file,
        kind: "workshop" as const,
        read() {
          const workshop = parseFile(WorkshopSchema, file);
          named(workshop.id, name);
          study.workshops.push({
            ...workshop,
            starter: readFileSync(join(home, "starter.py"), "utf8"),
            solution: readFileSync(join(home, "solution.py"), "utf8"),
          });
        },
      };
    }),
  ];
}

export function readStudy(folder = studyFolder()): Study {
  const study: Study = {
    tracks: parseFile(TracksSchema, join(folder, "tracks.yaml")),
    lessons: [],
    courses: [],
    paths: [],
    cases: [],
    workshops: [],
  };
  for (const source of studySources(study, folder)) {
    try {
      source.read();
    } catch (error) {
      throw new Error(`${source.file}: ${(error as Error).message}`, { cause: error });
    }
  }
  const order = new Map(study.tracks.map((track, index) => [track.id, index]));
  study.lessons.sort((a, b) => (order.get(a.track) ?? 99) - (order.get(b.track) ?? 99));
  study.courses.sort((a, b) => a.order - b.order);
  study.paths.sort((a, b) => a.order - b.order);
  return study;
}
