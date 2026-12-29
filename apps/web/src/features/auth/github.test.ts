import { describe, expect, it, vi } from "vitest";

vi.mock("../../lib/api", () => ({ apiOrigin: "https://api.example.test" }));

const { currentPage, githubProblem, githubStart, pageAfterSignIn } = await import("./github");
const site = "https://site.example.test";
const returnPath = (href: string) => new URL(href).searchParams.get("return_to") ?? "";

describe("GitHub sign-in addresses", () => {
  it("brings the visitor back to the page where they started", () => {
    for (const from of ["/", "/lessons/adamw", "/map?track=signal&x=1", "/paths/über uns"]) {
      const back = returnPath(githubStart(from));
      expect(back).toMatch(/^\/signin\/link\?from=[A-Za-z0-9/_.?=&%#-]*#complete$/);
      const after = pageAfterSignIn(new URL(back, site).search, site);
      expect(after).toBe(new URL(from, site).pathname + new URL(from, site).search);
    }
  });
  it("keeps the return path inside the limit of the API", () => {
    expect(returnPath(githubStart(`/${"x".repeat(600)}`))).toBe("/signin/link#complete");
  });
  it("sends the age answer only when it is given", () => {
    expect(githubStart("/")).not.toContain("age_confirmed");
    expect(new URL(githubStart("/", true)).searchParams.get("age_confirmed")).toBe("true");
  });
  it("never leaves the site and never loops", () => {
    for (const from of ["https://evil.test", "//evil.test", "/\\evil.test", "/signin/link", ""])
      expect(pageAfterSignIn(`?from=${encodeURIComponent(from)}`, site)).toBe("/settings");
    expect(pageAfterSignIn("", site)).toBe("/settings");
  });
  it("keeps the first page when sign-in starts again on the sign-in page", () => {
    const here = (pathname: string, search: string) => ({ pathname, search, origin: site });
    expect(currentPage(here("/map", "?x=1"))).toBe("/map?x=1");
    expect(currentPage(here("/signin/link", "?from=%2Fmap"))).toBe("/map");
    expect(currentPage(here("/signin/link", ""))).toBe("/settings");
  });
  it("has a sentence for an unknown reason", () => {
    expect(githubProblem("taken")).toBe("taken");
    expect(githubProblem("new-reason")).toBe("unavailable");
    expect(githubProblem(null)).toBe("unavailable");
  });
});
