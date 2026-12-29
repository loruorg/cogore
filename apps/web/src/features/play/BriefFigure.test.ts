import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import english from "../../../../../packages/i18n/messages/en.json";
import { type Translate, translator } from "../../lib/i18n";
import { cardHtml } from "../figures/build";
import { figureTexts } from "../figures/texts";
import { BriefFigure } from "./BriefFigure";

const t: Translate = translator(english);
const brief = (world: string, span: string, type: string) =>
  renderToStaticMarkup(createElement(BriefFigure, { world, span, type, t }));
const readout = (html: string) =>
  html.match(/<p class="fx-readout"([^>]*)><span data-fx-readout([^>]*)>([^<]*)<\/span>/);

describe("brief figure readout", () => {
  it("shows no values on Estimate, Choose and Order levels", () => {
    for (const [world, span, type] of [
      ["light", "planet", "estimate"],
      ["light", "planet", "order"],
      ["light", "planet", "choose"],
      ["metal", "node", "estimate"],
      ["metal", "rack", "estimate"],
    ] as const) {
      const html = brief(world, span, type);
      const [, p, span_, value] = readout(html) ?? [];
      expect(p, `${world} ${type}`).toBe(" hidden");
      expect(span_).toContain('data-template=""');
      expect(value).toBe("");
      expect(html).not.toMatch(/ ms one way| req\/s · CPU|limit .* each/);
    }
  });

  it("keeps the input words for the control", () => {
    const html = brief("light", "planet", "estimate");
    expect(html).toContain(`data-w-land-fiber="${english["figures.planet.land-fiber"]}"`);
  });

  it("shows the readout on Build, Tune and Survive levels", () => {
    for (const type of ["build", "tune", "survive"]) {
      const [, p, , value] = readout(brief("light", "planet", type)) ?? [];
      expect(p).toBe("");
      expect(value).toMatch(/one way/);
    }
  });

  it("an empty readout template hides the readout line", () => {
    const html = cardHtml("rack", { ...figureTexts("rack", t), readout: "" });
    expect(readout(html)?.[1]).toBe(" hidden");
  });
});
