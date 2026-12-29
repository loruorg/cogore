import { existsSync, readdirSync, readFileSync } from "node:fs";
import type { BuiltLevel, LevelText, PartSpec, PlayerAnswer, TestReport } from "@cogore/schema";
import type { SimOutputSummary } from "@cogore/sim";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AnswerStage } from "../AnswerStage";
import { initialAnswer } from "../PuzzleAnswer";
import { WorkedAnswer } from "../WorkedAnswer";

const root = new URL("../../../../../../packages/content/", import.meta.url);
const json = <T>(path: string): T => JSON.parse(readFileSync(new URL(path, root), "utf8")) as T;

/** A level as the play page gets it, built from the content sources. */
function load(world: string, id: string) {
  const raw = json<BuiltLevel["spec"]>(`levels/${world}/${id}.json`);
  // The pack build fills absent bounds with null.
  const spec = {
    ...raw,
    targets: raw.targets.map((target) => ({
      ...target,
      class: target.class ?? null,
      min: target.min ?? null,
      max: target.max ?? null,
    })),
  };
  const boards: BuiltLevel["boards"] = {};
  for (const outcome of Object.values(spec.choose?.simulate ?? {}))
    boards[outcome.board.board] = json(`levels/${world}/${outcome.board.board.slice(2)}`);
  const level = { spec, par: {}, boards } as unknown as BuiltLevel;
  const words = json<LevelText>(`text/en/levels/${world}/${id}.json`);
  const types = new Set(Object.values(boards).flatMap((board) => board.parts.map((p) => p.type)));
  // Path lab parts (hardware) live in the path catalog: such levels draw in the browser only.
  const known = [...types].filter((type) =>
    existsSync(new URL(`catalog/parts/${type}.json`, root)),
  );
  const catalog = known.map((type) => json<PartSpec>(`catalog/parts/${type}.json`));
  return { level, words, catalog, complete: known.length === types.size };
}
const output = (pass: boolean) => ({ report: { pass } }) as unknown as SimOutputSummary;
function stage(world: string, id: string, checked: boolean | null, answer?: PlayerAnswer) {
  const { level, words, catalog } = load(world, id);
  return renderToStaticMarkup(
    createElement(AnswerStage, {
      level,
      words,
      catalog,
      answer: answer ?? initialAnswer(level),
      change: () => {},
      disabled: false,
      announce: () => {},
      hint: null,
      showGoals: Boolean(level.spec.choose),
      report: null,
      testing: false,
      output: checked === null ? null : output(checked),
    }),
  );
}
const count = (html: string, pattern: RegExp) => html.match(pattern)?.length ?? 0;

describe("answer stage without JavaScript (server render)", () => {
  it("shows the Order cards in a list with move buttons and no values", () => {
    const html = stage("signal", "signal-03", null);
    expect(html).toContain('aria-label="Order answer"');
    expect(count(html, /<li /g)).toBe(8);
    expect(html).toContain("CPU cache read");
    expect(html).toContain('aria-label="Move CPU cache read up"');
    // the value that the order sorts by stays hidden before Check.
    expect(html).not.toMatch(/\d (ns|µs|ms)</);
    expect(html).not.toContain("Your place");
  });
  it("shows marks and log time bars on Order cards after Check", () => {
    const html = stage("signal", "signal-03", false);
    expect(html).toContain("Your place: ");
    expect(html).toContain("pz-magnitude");
    expect(html).toContain(">1 ns<");
    expect(html).toContain(">120 ms<");
  });
  it("shows the Estimate field, its unit and the ruler, and hides the answer", () => {
    const html = stage("metal", "metal-01", null);
    expect(html).toContain("Your estimate (µs)");
    expect(html).toContain('role="slider"');
    expect(html).toContain('class="pz-token"');
    expect(html).not.toContain("1,004");
  });
  it("shows the Estimate answer, bands and worked terms after Check", () => {
    const html = stage("metal", "metal-01", true, { type: "estimate", value: 1000, unit: "us" });
    expect(html).toContain("Within 10%");
    expect(html).toContain("1,004 µs");
    expect(count(html, /class="pz-band"/g)).toBe(3);
    expect(count(html, /class="pz-term"/g)).toBe(4);
  });
  it("shows each Choose option as a radio with a board diagram", () => {
    const html = stage("signal", "signal-08", null);
    expect(count(html, /type="radio"/g)).toBe(3);
    expect(count(html, /<svg[^>]*role="img"/g)).toBe(3);
    expect(html).toContain("Three small servers");
    expect(html).not.toContain("Meets the goals");
  });
  it("shows the outcome of every Choose option after Check", () => {
    const html = stage("signal", "signal-08", false, { type: "choose", option: "two-small" });
    expect(count(html, /Misses the goals/g)).toBe(2);
    expect(count(html, /Meets the goals/g)).toBe(1);
    expect(html).toContain("Your pick");
  });
});

describe("worked answer in the report", () => {
  const worked = (world: string, id: string, answer: PlayerAnswer, pass: boolean) => {
    const { level, words } = load(world, id);
    return renderToStaticMarkup(
      createElement(WorkedAnswer, { level, words, answer, report: { pass } as TestReport }),
    );
  };
  it("draws log time bars in the right order for a failed Order", () => {
    const html = worked(
      "signal",
      "signal-03",
      { type: "order", steps: ["ocean", "mobile"] },
      false,
    );
    expect(count(html, /class="pz-bars-row"/g)).toBe(8);
    expect(html.indexOf("CPU cache read")).toBeLessThan(html.indexOf("Cross-ocean round trip"));
  });
  it("draws step lines and terms when the Order has no times", () => {
    const html = worked("wire", "wire-01", { type: "order", steps: [] }, false);
    expect(count(html, /class="pz-term"/g)).toBe(1);
    expect(html).toContain("pz-stack");
  });
  it("shows the ruler and the verdict for an Estimate", () => {
    const html = worked("metal", "metal-01", { type: "estimate", value: 5000, unit: "us" }, false);
    expect(html).toContain("Off by 398%");
    expect(html).toContain("pz-strip");
  });
  it("shows one outcome row per Choose option", () => {
    const html = worked("signal", "signal-08", { type: "choose", option: "one-big" }, false);
    expect(count(html, /<li /g)).toBe(3);
    expect(html).toContain("Your pick");
  });
});

describe("every shipped Choose level", () => {
  it("draws a diagram for each option", () => {
    const levels = new URL("levels/", root);
    const missing: string[] = [];
    let wide = 0;
    let checked = 0;
    for (const world of readdirSync(levels)) {
      for (const file of readdirSync(new URL(`${world}/`, levels))) {
        if (!/^[a-z]+-\d+\.json$/.test(file)) continue;
        const id = file.slice(0, -5);
        if (json<{ type: string }>(`levels/${world}/${file}`).type !== "choose") continue;
        if (!load(world, id).complete) continue;
        checked += 1;
        const html = stage(world, id, null);
        const options = count(html, /type="radio"/g);
        if (count(html, /<svg[^>]*role="img"/g) !== options || options < 2) missing.push(id);
        if (html.includes("data-wide")) wide += 1;
      }
    }
    expect(checked).toBeGreaterThan(40);
    expect(missing).toEqual([]);
    // Most boards fit a column card with their part names.
    expect(wide).toBeLessThan(10);
  }, 60_000);
});
