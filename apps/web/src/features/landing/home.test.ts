import { describe, expect, it } from "vitest";
import { posterSvg } from "./hero3d/poster";
import {
  chipNames,
  LOOP,
  labelSize,
  MARK,
  NUMBERS,
  POSTER_H,
  POSTER_W,
  phase,
  projector,
  SLAB,
  TAGS,
  tagAnchor,
  USERS,
} from "./hero3d/scene";
import { homeState } from "./home";

const core = [
  { id: "signal-01", title: "One hot server", concepts: ["load"] },
  { id: "signal-03", title: "Two servers", concepts: ["scale"] },
];
const words = {
  continue: "Continue: {title}",
  where: "Level {position} of {total}",
  openMap: "Open the map",
  done: "You finished the core path.",
  daily: "Daily, {date}",
  streak: "Streak {count}",
};
const now = Date.parse("2026-10-12T12:00:00Z");

describe("homeState", () => {
  it("is null on a first visit", () => {
    expect(homeState(core, () => null, words, now)).toBeNull();
  });

  it("names the next level in the action and adds the Daily and the streak", () => {
    const state = homeState(core, (id) => (id === "signal-01" ? now : null), words, now, 4);
    expect(state?.label).toBe("Continue: Two servers");
    expect(state?.where).toBe("Level 2 of 2");
    expect(state?.href).toBe("/play/signal-03");
    expect(state?.line.map((item) => item.text)).toEqual(["Daily, October 12", "Streak 4"]);
  });

  it("leaves the streak out when there is none", () => {
    const state = homeState(core, (id) => (id === "signal-01" ? now : null), words, now, 0);
    expect(state?.line.map((item) => item.text)).toEqual(["Daily, October 12"]);
  });
});

describe("hero scene", () => {
  it("starts and ends each loop on the poster state", () => {
    for (const time of [0, LOOP - 0.01, LOOP]) {
      const state = phase(time);
      expect(state.cacheOn).toBe(true);
      expect(state.goalOk).toBe(true);
      expect(state.lift).toBeLessThan(0.01);
      expect(state.cacheAlpha).toBe(1);
      expect(state.reads).toBe(NUMBERS.cached);
    }
  });

  it("overloads Postgres while the cache is away, then fails the goal", () => {
    const away = phase(MARK.drop - 0.1);
    expect(away.cacheOn).toBe(false);
    expect(away.cacheAlpha).toBe(0);
    expect(away.heat).toBeGreaterThan(0.95);
    expect(away.reads).toBe(NUMBERS.rate);
    expect(away.reads).toBeGreaterThan(NUMBERS.capacity);
    expect(away.goalOk).toBe(false);
  });

  it("drops the cache with a spring and drains the heat before the goal passes", () => {
    const land = phase(MARK.land + 0.001);
    expect(land.cacheOn).toBe(true);
    expect(land.energize).toBeGreaterThan(0.95);
    // Squash on contact: lower and wider.
    expect(land.stretch).toBeLessThan(0.85);
    expect(land.spread).toBeGreaterThan(1.05);
    expect(phase(MARK.land + 1.2).stretch).toBeCloseTo(1, 2);
    expect(phase(MARK.pass - 0.01).goalOk).toBe(false);
    const pass = phase(MARK.pass + 0.01);
    expect(pass.goalOk).toBe(true);
    expect(pass.reads).toBe(NUMBERS.cached);
    expect(pass.heat).toBeLessThan(phase(MARK.land).heat);
  });

  it("uses the numbers of the landing model", () => {
    expect(NUMBERS.rate).toBe(2000);
    expect(NUMBERS.capacity).toBe(1000);
    expect(NUMBERS.cached).toBe(160);
  });

  it("projects the board and the readouts inside the poster", () => {
    const project = projector();
    for (const x of [-SLAB.w / 2, SLAB.w / 2])
      for (const z of [-SLAB.d / 2, SLAB.d / 2]) {
        const [px, py] = project([x, 0, z]);
        expect(px).toBeGreaterThan(0);
        expect(px).toBeLessThan(POSTER_W);
        expect(py).toBeGreaterThan(0);
        expect(py).toBeLessThan(POSTER_H);
      }
    for (const point of Object.values(TAGS)) {
      const [left, top] = tagAnchor(point);
      expect(left).toBeGreaterThan(5);
      expect(left).toBeLessThan(95);
      expect(top).toBeGreaterThan(5);
      expect(top).toBeLessThan(95);
    }
  });
});

describe("hero poster", () => {
  it("is one described picture with the part names on the chips", () => {
    const svg = posterSvg({ alt: "A board <with> parts", users: "Nutzer" });
    expect(svg).toMatch(
      /^<svg class="h3-poster"[^>]* role="img" aria-label="A board &lt;with&gt; parts"/,
    );
    for (const name of ["Nutzer", "API", "Redis", "Postgres"])
      expect(svg).toContain(`>${name}</text>`);
    expect(svg).not.toMatch(/#[0-9a-f]{3,6}\b/i);
  });

  it("fits a long client name on its chip", () => {
    expect(labelSize(USERS, "Kullanıcılar")).toBeLessThan(labelSize(USERS, "Users"));
    expect(chipNames("Users").cache).toBe("Redis");
  });
});
