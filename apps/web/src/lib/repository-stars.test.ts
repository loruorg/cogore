import { afterEach, describe, expect, it, vi } from "vitest";
import {
  buildStars,
  compactStars,
  readStars,
  scheduleStarUpdate,
  starLabel,
} from "./repository-stars";

const endpoint = "https://api.cogore.com/v1/github/stars";

describe("repository stars", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it.each([
    [0, "0"],
    [987, "987"],
    [1000, "1k"],
    [1234, "1.2k"],
    [12345, "12k"],
    [999999, "1M"],
  ] as const)("formats %i as %s", (count, expected) => {
    expect(compactStars(count, "en")).toBe(expected);
  });

  it("uses the page language and keeps the full count in the accessible name", () => {
    expect(compactStars(1234, "fr")).toMatch(/^1,2\s?k$/);
    expect(compactStars(12000, "ja")).toBe("1.2万");
    expect(starLabel(12345, "de", "GitHub · Sterne {count}")).toBe("GitHub · Sterne 12.345");
  });

  it("reads one build snapshot for concurrent pages and sends no credentials", async () => {
    const request = vi.fn().mockResolvedValue(Response.json({ stars: 0 }));
    vi.stubGlobal("fetch", request);
    expect(await Promise.all([buildStars(endpoint), buildStars(endpoint)])).toEqual([0, 0]);
    expect(request).toHaveBeenCalledTimes(1);
    expect(request).toHaveBeenCalledWith(
      endpoint,
      expect.objectContaining({
        credentials: "omit",
        referrerPolicy: "no-referrer",
        redirect: "error",
      }),
    );
  });

  it.each(["idle", "timer"])("skips the %s refresh when navigation starts", (mode) => {
    for (const event of ["beforeunload", "pagehide", null]) {
      const schedule = vi.fn<(run: () => void) => void>();
      const page = Object.assign(new EventTarget(), {
        requestIdleCallback: mode === "idle" ? schedule : undefined,
        setTimeout: mode === "timer" ? schedule : undefined,
      });
      vi.stubGlobal("window", page);
      const update = vi.fn();
      scheduleStarUpdate(update);
      if (event) page.dispatchEvent(new Event(event));
      expect(schedule).toHaveBeenCalledOnce();
      schedule.mock.calls[0]?.[0]();
      expect(update).toHaveBeenCalledTimes(event ? 0 : 1);
    }
  });

  it("never substitutes zero for a missing count or a failed read", async () => {
    const request = vi.fn();
    vi.stubGlobal("fetch", request);
    for (const stars of [null, undefined, -1, 0.25, "13", Number.MAX_SAFE_INTEGER + 1]) {
      request.mockResolvedValueOnce(Response.json({ stars }));
      expect(await readStars(endpoint)).toBeNull();
    }
    request
      .mockResolvedValueOnce(Response.json({ stars: 0 }, { status: 503 }))
      .mockResolvedValueOnce(new Response("not JSON"))
      .mockRejectedValueOnce(new Error("offline"));
    for (let i = 0; i < 3; i++) expect(await readStars(endpoint)).toBeNull();
  });
});
