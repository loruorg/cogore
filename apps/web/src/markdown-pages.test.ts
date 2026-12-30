import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { LIMIT, markdownOf, writeMarkdown } from "../markdown-pages.mjs";

const body = (html: string) => `<html><body><main id="main">${html}</main></body></html>`;
const copy = (html: string, copies: string[] = []) =>
  markdownOf(body(`<h1>Title</h1>${html}`), "/lessons/x", new Set(copies))
    .split("\n\n")
    .slice(2)
    .join("\n\n")
    .trimEnd();

describe("the Markdown copy of a page", () => {
  it("starts with the title and the address of the page", () => {
    expect(markdownOf(body("<p>Lead</p><h1>Costs &amp; limits</h1>"), "/about")).toBe(
      "# Costs & limits\n\nhttps://cogore.com/about\n\nLead\n",
    );
  });
  it("keeps text, links, tables and code", () => {
    expect(
      copy('<p>Read <a href="/lessons/adamw">AdamW</a> or <a href="/map?x=1">play</a>.</p>', [
        "/lessons/adamw",
      ]),
    ).toBe(
      "Read [AdamW](https://cogore.com/lessons/adamw.md) or [play](https://cogore.com/map?x=1).",
    );
    expect(
      copy(
        "<table><thead><tr><th>Step</th><th>Time</th></tr></thead><tbody><tr><th><span>L1</span><span>One core</span></th><td>1 ns</td></tr></tbody></table>",
      ),
    ).toBe("| Step | Time |\n| --- | --- |\n| L1, One core | 1 ns |");
    expect(copy('<pre><code>if a &lt; b:\n    print("x")\n</code></pre>')).toBe(
      '```\nif a < b:\n    print("x")\n```',
    );
    expect(copy("<dl><div><dt>Cost</dt><dd>20 USD</dd></div></dl>")).toBe("- Cost: 20 USD");
    expect(copy("<ol><li>One</li><li>Two<ul><li>Deep</li></ul></li></ol>")).toBe(
      "1. One\n2. Two\n   - Deep",
    );
  });
  it("makes one row of a link card, a linked heading and a course step", () => {
    expect(
      copy(
        '<ul><li><a href="/learn/caching"><span>Caching</span><span>Keep copies.</span></a></li></ul>',
      ),
    ).toBe("- [Caching](https://cogore.com/learn/caching): Keep copies.");
    expect(copy('<ul><li><h2><a href="/blog/a">Post</a></h2><p>Text</p></li></ul>')).toBe(
      "- **[Post](https://cogore.com/blog/a)**\n  Text",
    );
    expect(
      copy(
        '<ol><li class="step"><details><summary><span class="step-title">Logs</span><span class="step-kind">Lesson</span><span data-time="15 min">15 min</span></summary><a href="/lessons/logs">Read</a></details></li></ol>',
      ),
    ).toBe("- [Logs](https://cogore.com/lessons/logs): Lesson, 15 min");
  });
  it("leaves out controls, hidden parts and live parts", () => {
    expect(
      copy(
        '<nav>Menu</nav><p>Text<span class="sr-only"> more</span></p><button>Run</button><div hidden>No</div><div aria-hidden="true">No</div><section data-no-copy><h2>Live</h2></section><style>p{}</style>',
      ),
    ).toBe("Text");
  });
  it("writes mathematics as one line", () => {
    const math = (inner: string) => copy(`<p><math><mrow>${inner}</mrow></math></p>`);
    expect(
      math(
        "<mi>B</mi><mo>=</mo><mfrac><mrow><mi>λ</mi><mi>N</mi><mi>a</mi></mrow><mrow><mn>1</mn><mo>−</mo><mi>b</mi></mrow></mfrac>",
      ),
    ).toBe("B = λNa / (1 − b)");
    expect(math("<msup><mi>x</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msup>")).toBe(
      "`x^(n + 1)`",
    );
    expect(
      math("<msub><mi>d</mi><mtext>model</mtext></msub><mo>≤</mo><msqrt><mn>8</mn></msqrt>"),
    ).toBe("`d_model ≤ sqrt(8)`");
    expect(math("<mi>log</mi><mo>\u2061</mo><mi>x</mi>")).toBe("log x");
    expect(
      math(
        "<msub><mi>p</mi><mi>i</mi></msub><msub><mi>v</mi><mi>i</mi></msub><mo>,</mo><mn>2</mn>",
      ),
    ).toBe("`p_i v_i, 2`");
  });
  it("names a lab, a quiz and the gap of a card", () => {
    expect(
      copy(
        '<section class="lab"><h3 class="lab-title">Fill the slots</h3><p data-first>Drag A.</p><div data-lab="batch"><b>9</b></div></section>',
        ["/labs/batch"],
      ),
    ).toBe("Interactive lab: [Fill the slots](https://cogore.com/labs/batch.md). Drag A.");
    expect(
      copy(
        '<div data-quiz="x"><astro-island props="{&quot;prompt&quot;:1,&quot;prompt&quot;:2}"></astro-island></div>',
      ),
    ).toBe("2 questions with answers: https://cogore.com/lessons/x#quiz");
    expect(copy('<p>It is <span class="study-gap" role="img"></span> tokens.</p>')).toBe(
      "It is ___ tokens.",
    );
  });
  it("shortens a list that is too long for one read", () => {
    const rows = Array.from(
      { length: 400 },
      (_, i) =>
        `<li><a href="/learn/c${i}"><b>C${i}</b><span>${"word ".repeat(30)}</span></a></li>`,
    ).join("");
    const text = copy(`<ul>${rows}</ul>`);
    expect(text.length).toBeLessThan(LIMIT);
    expect(text.split("\n")[399]).toBe("- [C399](https://cogore.com/learn/c399)");
  });
});

describe("the copies of a build", () => {
  let root: string | undefined;
  afterAll(async () => {
    if (root) await rm(root, { recursive: true, force: true });
  });
  it("writes a copy of each listed page and the index of the pages", async () => {
    root = await mkdtemp(path.join(tmpdir(), "cogore-markdown-"));
    const page = (title: string, robots: string, main: string) =>
      `<head><title>${title} | Cogore</title><meta name="description" content="About ${title}."><meta name="robots" content="${robots}, follow"></head>${body(main)}`;
    const files: Record<string, string> = {
      "index.html": page("Home", "index", "<h1>Home</h1>"),
      "map.html": page("Levels", "index", "<h1>Levels</h1><p>Lead</p>"),
      "l/signal-01.html": page(
        "A slow database",
        "index",
        '<h1>A slow database</h1><ul class="level-meta"><li class="read-chip">Build</li></ul>',
      ),
      "sandbox.html": page("Sandbox", "noindex", "<h1>Sandbox</h1>"),
      "play/signal-01.html": page("Play", "noindex", "<h1>Play</h1>"),
    };
    await mkdir(path.join(root, "l"));
    await mkdir(path.join(root, "play"));
    for (const [name, html] of Object.entries(files)) await writeFile(path.join(root, name), html);
    expect(await writeMarkdown(root)).toBe(3);
    const read = (name: string) => readFile(path.join(root as string, name), "utf8");
    // A page with little text says what it is.
    expect(await read("index.md")).toBe("# Home\n\nhttps://cogore.com/\n\nAbout Home.\n");
    expect(await read("map.md")).toBe(
      "# Levels\n\nhttps://cogore.com/map\n\nAbout Levels.\n\nThese 1 levels have a page with their goals and limits. The others are only in the game.\n\n- [A slow database](https://cogore.com/l/signal-01.md): Build\n",
    );
    await expect(read("sandbox.md")).rejects.toThrow();
    const index = JSON.parse(await read("page-index.json")) as { pages: unknown[][] };
    expect(index.pages).toEqual([
      ["/", "Home", "About Home.", true],
      ["/l/signal-01", "A slow database", "About A slow database.", true],
      ["/map", "Levels", "About Levels.", true],
      ["/sandbox", "Sandbox", "About Sandbox.", false],
    ]);
  });
});
