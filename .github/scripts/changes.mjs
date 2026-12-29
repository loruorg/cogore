import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

export const lesson = /^packages\/content\/study\/lessons\/[a-z0-9-]+\/([a-z0-9-]+)\.yaml$/;
const lab = /^apps\/web\/src\/features\/labs\/([a-z0-9-]+)\//;

export function studyOnly(paths) {
  return (
    paths.length > 0 &&
    paths.every(
      (path) =>
        lesson.test(path) ||
        /^packages\/content\/study\/(?:paths|cases|courses)\/[a-z0-9-]+\.yaml$/.test(path),
    )
  );
}

export function changedPaths() {
  // A rename must include the old path, even when it moves code into a lesson folder.
  const paths = execFileSync(
    "git",
    ["diff", "--no-renames", "--name-only", "-z", "HEAD^1", "HEAD"],
    { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  return paths.split("\0").filter(Boolean);
}

export function areas(paths) {
  const labels = new Set();
  const pages = new Set();
  for (const path of paths) {
    const id = lesson.exec(path)?.[1];
    const model = lab.exec(path)?.[1];
    if (id) {
      labels.add("lessons");
      pages.add(`lessons/${id}`);
    }
    if (path.startsWith("apps/web/src/features/labs/")) {
      labels.add("labs");
      if (model && model !== "kit") pages.add(`labs/${model}`);
    }
    if (path.startsWith("packages/content/")) labels.add("content");
    if (/^(?:apps\/web\/|packages\/(?:ui|board)\/)/.test(path)) labels.add("web");
    if (/^(?:crates\/|Cargo\.|rust-toolchain\.|\.cargo\/)/.test(path)) labels.add("rust");
    if (/^(?:\.github\/|infra\/)/.test(path)) labels.add("ci");
    if (/^packages\/(?:i18n|content\/text)\//.test(path)) labels.add("translations");
    if (path.startsWith("docs/") || path.endsWith(".md")) labels.add("documentation");
  }
  return { labels: [...labels], pages: [...pages] };
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const study = process.env.GITHUB_EVENT_NAME === "pull_request" && studyOnly(changedPaths());
  appendFileSync(process.env.GITHUB_OUTPUT, `study=${study}\n`);
}
