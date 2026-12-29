import { readFileSync } from "node:fs";
import path from "node:path";
import { verifyChallengeRelease } from "./challenge-release-verifier.mjs";

/** Rust owns publication policy. The image builder uses its exact page set. */
export function challengeImageScope({
  root,
  pack,
  env = process.env,
  verify = verifyChallengeRelease,
}) {
  if (env.COGORE_CHALLENGE_MODE === "development") return { mode: "development" };
  if (env.COGORE_CHALLENGE_MODE && env.COGORE_CHALLENGE_MODE !== "production")
    throw new Error("The challenge image mode is invalid.");
  const input = path.resolve(
    env.COGORE_CHALLENGE_RELEASE_INPUT ?? path.join(pack, "challenge-release.json"),
  );
  const dated = path.resolve(
    env.COGORE_CHALLENGE_DATED_SOURCE ??
      path.join(root, "packages/content/challenge-versions.json"),
  );
  const before = readFileSync(input);
  verify({ root, pack, input, dated });
  if (!before.equals(readFileSync(input)))
    throw new Error("The challenge release changed during image verification.");
  const release = JSON.parse(before);
  return {
    mode: "published",
    release,
    pages: Object.fromEntries(
      Object.entries(release.locales).map(([locale, value]) => [locale, value.pageIds]),
    ),
  };
}

export function selectedChallengeImages(core, locales, scope) {
  if (scope?.mode === "development")
    return Object.fromEntries(
      locales.map((locale) => [locale, { ids: Object.keys(core.challenges), index: true }]),
    );
  if (scope?.mode !== "published" || !scope.pages)
    throw new Error(
      "Challenge images need a verified publication scope or explicit development mode.",
    );
  return Object.fromEntries(
    Object.entries(scope.pages).map(([locale, pages]) => {
      if (
        !locales.includes(locale) ||
        !Array.isArray(pages) ||
        new Set(pages).size !== pages.length
      )
        throw new Error("The challenge image publication scope is invalid.");
      const ids = pages
        .filter((id) => id !== "challenge-index")
        .map((id) => {
          if (
            typeof id !== "string" ||
            !id.startsWith("challenge:") ||
            !core.challenges[id.slice(10)]
          )
            throw new Error("The challenge image page is unknown.");
          return id.slice(10);
        });
      if (!ids.length) throw new Error("The challenge image catalog is empty.");
      return [locale, { ids, index: pages.includes("challenge-index") }];
    }),
  );
}
