import type { APIRoute, GetStaticPaths } from "astro";
import { studyContent } from "../../features/study/content";

/** The file that the learner downloads: `/workshops/{id}.py`. */
export const getStaticPaths = (() =>
  studyContent().workshops.map(({ id, starter }) => ({
    params: { id },
    props: { starter },
  }))) satisfies GetStaticPaths;

export const GET: APIRoute<{ starter: string }> = ({ props }) =>
  new Response(props.starter, { headers: { "content-type": "text/plain; charset=utf-8" } });
