import type { APIRoute, GetStaticPaths } from "astro";
import { studyContent } from "../../../features/study/content";

/** The solved file, for a side by side comparison in an editor: `/workshops/solutions/{id}.py`. */
export const getStaticPaths = (() =>
  studyContent().workshops.map(({ id, solution }) => ({
    params: { id },
    props: { solution },
  }))) satisfies GetStaticPaths;

export const GET: APIRoute<{ solution: string }> = ({ props }) =>
  new Response(props.solution, { headers: { "content-type": "text/plain; charset=utf-8" } });
