import type { APIRoute, GetStaticPaths } from "astro";
import { graphFile, questionFile } from "../../../features/review/build";

export const getStaticPaths = (() =>
  graphFile().tracks.map(({ id }) => ({ params: { track: id } }))) satisfies GetStaticPaths;
export const GET: APIRoute = ({ params }) => Response.json(questionFile(params.track as string));
