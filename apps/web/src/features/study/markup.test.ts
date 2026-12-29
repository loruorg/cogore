import { describe, expect, it } from "vitest";
import { mathHtml, studyHtml, studyInline, studyPlain } from "./markup";
import { mathLetters } from "./mathml";

describe("study markup", () => {
  it("escapes HTML in text, code and table cells", () => {
    expect(studyInline("a <b> & `<i>`")).toBe("a &lt;b&gt; &amp; <code>&lt;i&gt;</code>");
    expect(studyHtml("| <x> | b |\n|---|--:|\n| `a|b` | $|x|$ |")).toContain("&lt;x&gt;");
    expect(studyHtml('<script>alert("x")</script>')).not.toContain("<script>");
  });
  it("renders math as MathML with no TeX left in the page", () => {
    const html = mathHtml("\\frac{1}{2}");
    expect(html).toMatch(/^<math[^>]*>/u);
    expect(html).toContain("<mfrac>");
    expect(html).not.toContain("annotation");
    expect(html).not.toContain("style=");
    expect(mathHtml("x", true)).toContain('display="block"');
  });
  it("uses real letters for bold, script and double-struck", () => {
    expect(mathHtml("\\mathbf{W}\\mathcal{L}\\mathbb{R}\\mathbb{1}")).toMatch(/𝐖.*ℒ.*ℝ.*𝟙/u);
    expect(mathLetters("Az9α", "bold")).toBe("𝐀𝐳𝟗𝛂");
    expect(mathLetters("x", "normal")).toBe("x");
  });
  it("sets the spaces of TeX", () => {
    expect(mathHtml("\\ln V")).toContain('<mspace width="0.1667em"></mspace><mi>V</mi>');
    expect(mathHtml("\\ln(V)")).not.toContain("mspace");
    expect(mathHtml("\\log_2 x")).toContain("mspace");
    expect(mathHtml("x_{t+1}")).toContain('<mo lspace="0" rspace="0">+</mo>');
    expect(mathHtml("a = -b")).toContain('<mo form="prefix" lspace="0" rspace="0">−</mo>');
    expect(mathHtml("a - b")).toContain("<mo>−</mo>");
  });
  it("stops on math that is wrong", () => {
    expect(() => mathHtml("\\frac{1}")).toThrow();
    expect(() => studyHtml("$$\nx = 1")).toThrow(/no end/u);
  });
  it("keeps Markdown characters inside code and math", () => {
    expect(studyInline("`**a**` and **b `c` $d$**")).toMatch(
      /^<code>\*\*a\*\*<\/code> and <strong>b <code>c<\/code> <math[\s\S]*<\/strong>$/u,
    );
    expect(studyInline("$a_1 * b_2$ and $c_1 * d_2$")).not.toContain("<strong>");
    expect(studyInline("USD \\$5")).toBe("USD $5");
  });
  it("keeps a formula and its full stop on one line", () => {
    expect(studyInline("It is $x$.")).toMatch(
      /<span class="study-keep"><math.*<\/math>\.<\/span>/u,
    );
  });
  it("lets a long formula in a line break after a sign", () => {
    const html = studyInline("so $\\ln 128000 = \\ln 128 + \\ln 1000 = 7 \\cdot 0.693 + 6.908$.");
    expect(html.match(/<wbr>/gu)?.length).toBeGreaterThan(1);
    expect(html).toMatch(/<span class="study-keep"><math(?:(?!<math).)*<\/math>\.<\/span>$/u);
    expect(studyHtml("$$\na = b + c + d + e + f + g + h + i + j\n$$")).not.toContain("<wbr>");
    expect(studyInline("Use `SELECT a, b, c FROM t WHERE x = 1 ORDER BY a`.")).not.toContain(
      "keep",
    );
  });
  it("makes paragraphs, display math, lists and code", () => {
    const html = studyHtml(
      "One\ntwo.\n\n$$\nx = 1\n$$\n\n- a\n  goes on\n- b\n  - c\n\n1. d\n2. e\n\n```\nx < 1\n```",
    );
    expect(html).toContain("<p>One two.</p>");
    expect(html).toContain('<div class="study-math"');
    expect(html).toContain("<ul><li>a goes on</li><li>b<ul><li>c</li></ul></li></ul>");
    expect(html).toContain("<ol><li>d</li><li>e</li></ol>");
    expect(html).toContain("<code>x &lt; 1</code>");
  });
  it("splits table cells at bars outside code and math", () => {
    const html = studyHtml("| a | b |\n|---|--:|\n| `x|y` | $|z|$ |");
    expect(html.match(/<td/gu)).toHaveLength(2);
    expect(html).toContain('<td data-side="end">');
  });
  it("gives plain text for attributes", () => {
    expect(studyPlain("The **loss** is $\\ln V$ in `nats`")).toBe("The loss is ln V in nats");
  });
});
