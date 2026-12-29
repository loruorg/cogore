import { describe, expect, it } from "vitest";
import { visitElement, visitText } from "../../../site-markdown.mjs";

interface Node {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: Node[];
}

/** A stand-in for the hast visitor context: it records each change. */
function context(parent?: Node) {
  const calls: [string, ...unknown[]][] = [];
  return {
    calls,
    removeNode: (node: Node) => calls.push(["remove", node.tagName]),
    replaceNode: (_node: Node, next: unknown) => calls.push(["replace", next]),
    setProperty: (_node: Node, key: string, value: unknown) => calls.push(["set", key, value]),
    wrapNode: (_node: Node, wrapper: Node) => calls.push(["wrap", wrapper.properties]),
    parent: () => parent,
  };
}
const element = (
  tagName: string,
  properties: Record<string, unknown> = {},
  children: Node[] = [],
) => ({
  type: "element",
  tagName,
  properties,
  children,
});

describe("site Markdown rules", () => {
  it("removes scripts, frames and event handlers", () => {
    const script = context();
    visitElement(element("script"), script);
    expect(script.calls).toEqual([["remove", "script"]]);
    const div = context();
    visitElement(element("div", { onClick: "alert(1)", id: "x" }), div);
    expect(div.calls).toEqual([["set", "onClick", null]]);
  });
  it("unwraps links to a local host or a script URL and drops such images", () => {
    const text = { type: "text", value: "localhost" };
    const link = context();
    visitElement(element("a", { href: "http://localhost:4321/" }, [text]), link);
    expect(link.calls).toEqual([["replace", [text]]]);
    const script = context();
    visitElement(element("a", { href: "javascript:alert(1)" }, [text]), script);
    expect(script.calls).toEqual([["replace", [text]]]);
    const image = context();
    visitElement(element("img", { src: "http://127.0.0.1/a.png" }), image);
    expect(image.calls).toEqual([["remove", "img"]]);
    const outside = context();
    visitElement(element("a", { href: "https://localhost.example/" }), outside);
    expect(outside.calls).toEqual([]);
  });
  it("makes a body H1 an H2, wraps tables and loads images lazily", () => {
    expect(visitElement(element("h1"), context())).toMatchObject({ tagName: "h2" });
    const table = context();
    visitElement(element("table"), table);
    expect(table.calls).toEqual([["wrap", { className: ["read-table"] }]]);
    const image = context();
    visitElement(element("img", { src: "/blog/a/b.png", alt: "" }), image);
    expect(image.calls).toEqual([
      ["set", "loading", "lazy"],
      ["set", "decoding", "async"],
    ]);
  });
  it("replaces an em dash in text and keeps it in code", () => {
    const dash = { type: "text", value: "A \u2014 B" };
    expect(visitText(dash, context(element("p")))).toEqual({ type: "text", value: "A - B" });
    expect(visitText(dash, context(element("code")))).toBeUndefined();
    expect(visitText({ type: "text", value: "A - B" }, context(element("p")))).toBeUndefined();
  });
});
