import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { areas } from "./changes.mjs";

const api = (path, ...args) =>
  JSON.parse(
    execFileSync("gh", ["api", `repos/${process.env.GITHUB_REPOSITORY}/${path}`, ...args], {
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
    }),
  );
export function triage({ workflow_run: run, repository }, request = api) {
  const repo = repository.full_name;
  if (run.event !== "pull_request" || !/^[0-9a-f]{40}$/.test(run.head_sha) || !run.head_repository)
    return;
  const list = (path) => request(path, "--paginate", "--slurp").flat();

  // Fork runs can omit pull_requests. Resolve the commit against the current open requests.
  const requests = list(`commits/${run.head_sha}/pulls?per_page=100`);
  for (const pr of requests) {
    if (
      pr.state !== "open" ||
      pr.head.sha !== run.head_sha ||
      pr.head.repo?.id !== run.head_repository?.id ||
      pr.base.repo.id !== repository.id
    )
      continue;
    const files = list(`pulls/${pr.number}/files?per_page=100`);
    const { labels } = areas(
      files.flatMap((file) => [file.filename, file.previous_filename].filter(Boolean)),
    );
    if (labels.length)
      request(
        `issues/${pr.number}/labels`,
        "-X",
        "POST",
        ...labels.flatMap((label) => ["-f", `labels[]=${label}`]),
      );

    const { pages } = areas(
      files.filter((file) => file.status !== "removed").map((file) => file.filename),
    );
    if (!pages.length || run.conclusion !== "success") continue;
    const marker = "<!-- cogore-study-preview -->";
    const comments = list(`issues/${pr.number}/comments?per_page=100`);
    const prior = comments.find(
      (comment) => comment.user.login === "github-actions[bot]" && comment.body.startsWith(marker),
    );
    const url = `https://github.com/${repo}/actions/runs/${run.id}`;
    const body = [
      marker,
      `[Review the lesson text and lab images](${url}) in the study summary for \`${run.head_sha.slice(0, 7)}\`.`,
      "",
      "Run `pnpm dev` to try the changes locally.",
      ...pages.slice(0, 5).map((page) => `- \`http://127.0.0.1:4321/${page}\``),
    ].join("\n");
    if (prior?.body === body || request(`pulls/${pr.number}`).head.sha !== run.head_sha) continue;
    request(
      prior ? `issues/comments/${prior.id}` : `issues/${pr.number}/comments`,
      "-X",
      prior ? "PATCH" : "POST",
      "-f",
      `body=${body}`,
    );
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  triage(JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, "utf8")));
}
