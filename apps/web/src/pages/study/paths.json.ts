import type { HomePath } from "../../features/landing/study-home";
import { studyContent } from "../../features/study/content";

/** The steps of every path, for the home page of a learner who comes back. */
export const GET = () =>
  Response.json(
    [...studyContent().paths, ...studyContent().courses].map(
      (path): HomePath => ({
        id: path.id,
        title: path.title,
        modules: path.modules.map((module) =>
          module.steps.map((step) => [
            `${step.kind}:${step.id}`,
            step.minutes,
            step.title,
            step.href,
          ]),
        ),
      }),
    ),
  );
