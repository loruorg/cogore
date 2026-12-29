import { apiOrigin } from "../../lib/api";

/** Why GitHub sign-in stopped. The API sends one of these in `/signin/link#github=...`. */
const problems = [
  "cancelled",
  "expired",
  "email",
  "taken",
  "other",
  "busy",
  "unavailable",
  "suspended",
] as const;
export type GithubProblem = (typeof problems)[number];

export function githubProblem(value: string | null): GithubProblem {
  return problems.find((problem) => problem === value) ?? "unavailable";
}

/**
 * The address that starts GitHub sign-in. `from` is the page to open afterwards. It goes
 * through GitHub in the return path, so the browser stores nothing for it.
 */
export function githubStart(from: string, ageConfirmed = false): string {
  const page = `/signin/link?from=${encodeURIComponent(from)}#complete`;
  // The API takes 512 characters of printable ASCII at most.
  const back = page.length <= 512 ? page : "/signin/link#complete";
  const url = new URL("/v1/auth/github/start", apiOrigin);
  url.searchParams.set("return_to", back);
  if (ageConfirmed) url.searchParams.set("age_confirmed", "true");
  return url.href;
}

/** The page to open after sign-in: a path of this site, or Settings. */
export function pageAfterSignIn(search: string, origin: string): string {
  const from = new URLSearchParams(search).get("from");
  if (!from?.startsWith("/")) return "/settings";
  const url = URL.canParse(from, origin) ? new URL(from, origin) : undefined;
  if (!url || url.origin !== origin || url.pathname.startsWith("/signin/")) return "/settings";
  return `${url.pathname}${url.search}`;
}

/** The page to come back to when sign-in starts here. The sign-in page passes on its own. */
export function currentPage({
  pathname,
  search,
  origin,
}: Pick<Location, "pathname" | "search" | "origin">): string {
  return pathname.startsWith("/signin/") ? pageAfterSignIn(search, origin) : pathname + search;
}
