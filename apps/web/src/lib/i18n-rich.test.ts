import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { dateText, withNodes } from "./i18n-rich";

const html = (text: string, nodes: Record<string, ReturnType<typeof createElement>>) =>
  renderToStaticMarkup(createElement("p", null, withNodes(text, nodes)));

describe("withNodes", () => {
  it("puts a node where its name stands", () => {
    expect(html("Sign in as {email}.", { email: createElement("strong", null, "a@b.c") })).toBe(
      "<p>Sign in as <strong>a@b.c</strong>.</p>",
    );
  });
  it("fills several names in any order", () => {
    const text = "{expires} after {eligible}";
    const nodes = {
      eligible: createElement("i", null, "1"),
      expires: createElement("b", null, "2"),
    };
    expect(html(text, nodes)).toBe("<p><b>2</b> after <i>1</i></p>");
  });
  it("keeps a name that has no node", () => {
    expect(html("Hello {name}", {})).toBe("<p>Hello {name}</p>");
  });
});

describe("dateText", () => {
  it("uses the day-first order of German", () => {
    expect(dateText("2026-10-15T12:00:00Z", "de")).toMatch(/^1[45]\.10\.2026/);
  });
  it("uses the year-first order of Japanese", () => {
    expect(dateText("2026-10-15T12:00:00Z", "ja")).toMatch(/^2026\/10\/1[45]/);
  });
});
