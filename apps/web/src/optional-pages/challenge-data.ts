import type { APIRoute, GetStaticPaths } from "astro";
import { challengeDataFiles } from "../lib/challenge-list-build";

/**
 * The data file of one challenge (`challengeDataPath`): the challenge list loads it only to
 * recheck a saved attempt. It is in the versioned content folder, so the service worker
 * keeps it after the first load.
 */
export const getStaticPaths = (() => {
  const { contentVersion, hash, files } = challengeDataFiles();
  return files.map(({ id, json }) => ({
    params: { version: contentVersion, file: `challenge-${id}.${hash}.json` },
    props: { json },
  }));
}) satisfies GetStaticPaths;

export const GET: APIRoute = ({ props }) =>
  new Response(props.json as string, { headers: { "Content-Type": "application/json" } });
