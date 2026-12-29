import type { APIRoute, GetStaticPaths } from "astro";
import { cardFile, graphFile } from "../../../features/review/build";

export const getStaticPaths = (() =>
  graphFile().tracks.map(({ id }) => ({ params: { track: id } }))) satisfies GetStaticPaths;
export const GET: APIRoute = ({ params }) => Response.json(cardFile(params.track as string));
