/**
 * Build switches. Accounts need the API service. When they are off, the site is a
 * static game that works offline, and no page calls the API.
 */
export const accountsEnabled = import.meta.env.PUBLIC_ACCOUNTS === "on";
/** Challenge pages ship only when their content is ready. */
export const challengesEnabled = import.meta.env.PUBLIC_CHALLENGES === "on";

interface BuildMark {
  /** `2026.10.11` */
  date: string | null;
  /** The short commit for the footer, and the full one for links into the source. */
  sha: string | null;
  revision: string | null;
}
/** Set by `astro.config.mjs` at build time. */
declare const __COGORE_BUILD__: BuildMark | undefined;
/** The release date and the commit of this build, when known. */
export const buildMark: BuildMark =
  typeof __COGORE_BUILD__ === "undefined"
    ? { date: null, sha: null, revision: null }
    : __COGORE_BUILD__;
