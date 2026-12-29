import { expect, it } from "vitest";
import { type Source, sourceLinks } from "./source-links";

const lesson: Source = { kind: "lesson", track: "math", id: "logs-and-exponents" };
const body = "Page #worked\nID & revision";
const links = (url: string | undefined, source: Source = lesson) =>
  sourceLinks(url, source, "123abc", "Logs & exponents", body);

it("does not show a link without a usable repository", () => {
  for (const value of [undefined, "", "/relative", "javascript:alert(1)", "https://example.org/"])
    expect(links(value)).toBeUndefined();
});

it("links each page to the build and supplies editable report fields", () => {
  const repo = "https://example.org/team/course";
  const result = links(`${repo}.git/`);
  expect(result?.file).toBe(
    `${repo}/blob/123abc/packages/content/study/lessons/math/logs-and-exponents.yaml`,
  );
  expect(links(repo, { kind: "case", id: "case-one" })?.file).toBe(
    `${repo}/blob/123abc/packages/content/study/cases/case-one.yaml`,
  );
  expect(links(repo, { kind: "lab", id: "lab-one" })?.file).toBe(
    `${repo}/tree/123abc/apps/web/src/features/labs/lab-one`,
  );
  const issue = new URL(result?.issue ?? "");
  expect(issue.pathname).toBe("/team/course/issues/new");
  expect(Object.fromEntries(issue.searchParams)).toEqual({
    template: "content-mistake.yml",
    title: "Logs & exponents",
    body,
    source: result?.file,
  });
});
