import { describe, expect, it } from "vitest";
import { githubRow } from "./github-row";

describe("GitHub row in the sign-in methods", () => {
  it("offers Connect only when the API has GitHub on", () => {
    expect(githubRow(false, { github: true })).toBe("connect");
    expect(githubRow(false, { github: false })).toBeNull();
    expect(githubRow(false, undefined)).toBeNull();
  });
  it("always lets a connected account disconnect", () => {
    expect(githubRow(true, { github: false })).toBe("disconnect");
    expect(githubRow(true, undefined)).toBe("disconnect");
    expect(githubRow(true, { github: true })).toBe("disconnect");
  });
});
