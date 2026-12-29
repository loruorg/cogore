export type Source =
  | { kind: "lesson"; id: string; track: string }
  | { kind: "case"; id: string }
  | { kind: "lab"; id: string };

export function sourceLinks(
  repository: string | undefined,
  source: Source,
  revision: string,
  title: string,
  body: string,
) {
  if (!repository || !URL.canParse(repository)) return;
  const url = new URL(repository);
  if (url.protocol !== "https:" || url.username || url.password) return;
  const path = url.pathname.replace(/\/+$/u, "").replace(/\.git$/u, "");
  if (!path) return;
  const root = url.origin + path;
  const issue = new URL(`${root}/issues/new`);
  issue.searchParams.set("template", "content-mistake.yml");
  issue.searchParams.set("title", title);
  issue.searchParams.set("body", body);
  const { id } = source;
  const file =
    source.kind === "lab"
      ? `tree/${revision}/apps/web/src/features/labs/${id}`
      : `blob/${revision}/packages/content/study/${source.kind === "case" ? "cases" : `lessons/${source.track}`}/${id}.yaml`;
  const sourceUrl = `${root}/${file}`;
  issue.searchParams.set("source", sourceUrl);
  return { issue: issue.href, file: sourceUrl };
}
