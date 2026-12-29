import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { afterAll, describe, expect, it, vi } from "vitest";
import { builtRoutePatterns, optionalRouteList, routeOfFile } from "../../optional-routes.mjs";
import {
  dailyDate,
  dailyDay,
  dailyNumber,
  FIRST_DAILY,
  msUntilNextDaily,
  timeLeft,
} from "./daily-number";
import { format, translator } from "./i18n";
import { routeSources } from "./routes";

vi.mock("./challenge-seo-build", () => ({ publishedChallengeRoutes: () => [] }));
vi.mock("./map-content", () => ({ readLevelMap: () => [{ id: "signal-01" }] }));

describe("route sources", () => {
  it("collects every source file and the core source has the site pages", () => {
    const sources = routeSources();
    expect(sources.map(([file]) => file)).toContain("./route-sources/core.ts");
    const core = sources.find(([file]) => file.endsWith("/core.ts"))?.[1]();
    expect(core?.map((route) => route.path)).toEqual(
      expect.arrayContaining(["/", "/map", "/about", "/privacy", "/terms", "/play/signal-01"]),
    );
  });
});

describe("optional routes", () => {
  const root = mkdtempSync(join(tmpdir(), "cogore-routes-"));
  afterAll(() => rmSync(root, { recursive: true, force: true }));
  const folder = (name: string) => {
    const path = join(root, name);
    mkdirSync(path, { recursive: true });
    return pathToFileURL(`${path}/`);
  };
  it("maps files to route patterns", () => {
    expect(routeOfFile("ranks.astro")).toBe("/ranks");
    expect(routeOfFile("room/index.astro")).toBe("/room");
    expect(routeOfFile("room/[id].astro")).toBe("/room/[id]");
    expect(routeOfFile("index.astro")).toBe("/");
  });
  it("adds reserved account pages only when their file exists and accounts are on", () => {
    const optional = folder("optional");
    writeFileSync(join(root, "optional/ranks.astro"), "");
    mkdirSync(join(root, "optional/room"));
    writeFileSync(join(root, "optional/room/[id].astro"), "");
    const on = optionalRouteList({ PUBLIC_ACCOUNTS: "on" }, optional).map(([route]) => route);
    expect(on).toEqual(expect.arrayContaining(["/daily", "/ranks", "/room/[id]"]));
    expect(on).not.toContain("/duel");
    expect(optionalRouteList({}, optional)).toEqual([]);
    const pages = folder("pages");
    writeFileSync(join(root, "pages/map.astro"), "");
    expect(builtRoutePatterns({ PUBLIC_ACCOUNTS: "on" }, pages, optional)).toEqual(
      expect.arrayContaining(["/map", "/ranks", "/daily"]),
    );
    expect(builtRoutePatterns({}, pages, optional)).toEqual(["/map"]);
  });
});

describe("daily number", () => {
  it("shows the day of a board, not its key", () => {
    expect(dailyDate(FIRST_DAILY)).toBe("2026-10-16");
    expect(dailyNumber(new Date("2026-10-16T00:00:00Z"))).toBe(FIRST_DAILY);
    expect(dailyDay(363, "en")).toBe("Dec 29, 2026");
    expect(dailyDay(363, "de")).toBe("29.12.2026");
    const folder = new URL("../../../../packages/i18n/messages/", import.meta.url);
    for (const locale of readdirSync(folder)) {
      const messages = JSON.parse(readFileSync(new URL(locale, folder), "utf8")) as Record<
        string,
        string
      >;
      for (const key of [
        "map.daily",
        "home.dailyShort",
        "ranks.caption.daily",
        "share.daily.passed",
      ])
        expect(messages[key], `${locale} ${key}`).toMatch(/^[^#№]*\{date\}/u);
    }
  });
  it("follows the UTC date from day one on 2026-01-01", () => {
    expect(dailyNumber(Date.UTC(2026, 0, 1))).toBe(1);
    expect(dailyNumber(Date.UTC(2026, 0, 1, 23, 59, 59))).toBe(1);
    expect(dailyNumber(Date.UTC(2026, 0, 2))).toBe(2);
    expect(dailyNumber(new Date("2026-10-11T12:00:00Z"))).toBe(284);
    expect(dailyNumber(Date.UTC(2025, 11, 31))).toBeUndefined();
    expect(dailyNumber(Number.NaN)).toBeUndefined();
  });
  it("counts the time left to 00:00 UTC", () => {
    expect(msUntilNextDaily(Date.UTC(2026, 5, 1, 23, 0))).toBe(3_600_000);
    expect(timeLeft(Date.UTC(2026, 5, 1, 21, 29, 30))).toEqual({ hours: 2, minutes: 31 });
  });
});

describe("messages", () => {
  it("fills placeholders and falls back to English per key", () => {
    expect(format("REV {date} · {sha}", { date: "2026.10.11", sha: "abc1234" })).toBe(
      "REV 2026.10.11 · abc1234",
    );
    expect(format("{a} {b}", { a: 1 })).toBe("1 {b}");
    expect(translator({})("nav.play")).toBe("Play");
    expect(translator({ "nav.play": "Jouer" })("nav.play")).toBe("Jouer");
  });
});
